//! The connection: a WebSocket to the world server, read on its own thread.

use lw_protocol::ws::{self, Parsed};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

pub enum Msg {
    /// One binary message and when it arrived.
    Data(Vec<u8>, Instant),
    Closed,
}

pub struct Link {
    sock: TcpStream,
    pub rx: Receiver<Msg>,
    mask: u32,
    out: Vec<u8>,
    pub bytes_in: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

pub fn connect(host: &str) -> Result<Link, String> {
    let addr = host.to_socket_addrs().map_err(|_| "The game server's address is not valid.".to_string())?.next().ok_or("no address")?;
    let mut sock = TcpStream::connect_timeout(&addr, Duration::from_secs(3)).map_err(|_| "The game server is not answering. Try again in a moment.".to_string())?;
    let _ = sock.set_nodelay(true);
    let _ = sock.set_read_timeout(Some(Duration::from_secs(3)));
    let req = format!(
        "GET /ws HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: bGl2aW5nd29ybGQtY2xpZW50\r\nSec-WebSocket-Version: 13\r\n\r\n"
    );
    sock.write_all(req.as_bytes()).map_err(|e| e.to_string())?;

    // Read the handshake reply; anything after the blank line is already game data.
    let mut inb = Vec::new();
    let mut buf = [0u8; 4096];
    let end = loop {
        if let Some(end) = inb.windows(4).position(|w| w == b"\r\n\r\n") {
            break end + 4;
        }
        match sock.read(&mut buf) {
            Ok(n) if n > 0 => inb.extend_from_slice(&buf[..n]),
            _ => return Err("The server did not complete the handshake".into()),
        }
    };
    if !inb.starts_with(b"HTTP/1.1 101") {
        return Err("The game server did not answer properly.".into());
    }
    inb.drain(..end);
    let _ = sock.set_read_timeout(None);
    // A send that cannot go out (the network dropped and the send buffer filled) fails
    // instead of freezing the game; the game then reconnects.
    let _ = sock.set_write_timeout(Some(Duration::from_secs(2)));

    let (tx, rx) = channel();
    let mut reader = sock.try_clone().map_err(|e| e.to_string())?;
    let bytes_in = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let counter = bytes_in.clone();
    std::thread::Builder::new()
        .name("net".into())
        .spawn(move || {
            let mut buf = [0u8; 16384];
            loop {
                let mut pos = 0;
                loop {
                    match ws::parse(&inb[pos..], 1 << 20) {
                        Parsed::Frame { opcode, start, len, used, .. } => {
                            if opcode == ws::OP_BINARY && len > 0 && tx.send(Msg::Data(inb[pos + start..pos + start + len].to_vec(), Instant::now())).is_err() {
                                return;
                            }
                            if opcode == ws::OP_CLOSE {
                                let _ = tx.send(Msg::Closed);
                                return;
                            }
                            pos += used;
                        }
                        Parsed::Incomplete => break,
                        Parsed::Invalid => {
                            let _ = tx.send(Msg::Closed);
                            return;
                        }
                    }
                }
                inb.drain(..pos);
                match reader.read(&mut buf) {
                    Ok(n) if n > 0 => {
                        counter.fetch_add(n as u64, std::sync::atomic::Ordering::Relaxed);
                        inb.extend_from_slice(&buf[..n]);
                    }
                    _ => {
                        let _ = tx.send(Msg::Closed);
                        return;
                    }
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(Link { sock, rx, mask: 0x9E37_79B9, out: Vec::new(), bytes_in })
}

impl Link {
    pub fn send(&mut self, payload: &[u8]) -> bool {
        // Client frames must be masked; the mask need not be secret, only varied.
        self.mask = self.mask.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.out.clear();
        ws::write_frame(&mut self.out, ws::OP_BINARY, payload, Some(self.mask.to_le_bytes()));
        self.sock.write_all(&self.out).is_ok()
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        let _ = self.sock.shutdown(std::net::Shutdown::Both);
    }
}
