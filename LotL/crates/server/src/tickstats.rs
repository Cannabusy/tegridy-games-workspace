//! Tick diagnostics (STAB-015, Austin's 2026-12-17 directive §1): where every tick's time goes,
//! cheap enough to run on the live server all the time.
//!
//! Per tick the game loop hands over its phase times and what it handled (commands by kind,
//! periodic jobs). This keeps:
//!
//! - histograms of the tick's whole work (every phase, start to end) and of the gap between
//!   tick starts (what a player feels: work plus sleep plus any time the process was not
//!   running), with p50/p95/p99/p99.9/max and counts over 50, 100, 250 and 500 ms;
//! - the sum and the worst of each phase, and the time spent on each kind of command;
//! - since the start (served on `/status` as `ticks`) and per five minutes (one line in
//!   `data/tickstats.log`, with the machine's state: process CPU, CPU steal and iowait, pressure
//!   stall figures, memory).
//!
//! Aggregates only: counts and times, never an account, a name or an address, so the lines can
//! be printed by a release or a log pull from a public repository.

use std::time::Instant;

/// The tick's phases, in order. `input`: claims news, network commands, player inputs.
/// `sim`: the kernel step. `brains`: residents and seats. `frame`: the snapshot frame.
/// `status`: the status document (once a second). `social`: friends, clans, names, minimap
/// mates, layouts and places sent. `save`: the 20 s save snapshot and the restart files.
/// `logs`: Market, economy, item and abuse lines. `handover`: claims between worlds.
pub const PHASES: [&str; 9] = ["input", "sim", "brains", "frame", "status", "social", "save", "logs", "handover"];
pub const P: usize = PHASES.len();

/// Command kinds counted and timed in the input phase. `edit` is the live layout and place
/// editor (admin ops 27-30); `admin` every other admin request.
pub const KINDS: [&str; 12] = ["roster", "join", "delete", "leave", "inputs", "action", "trade", "chat", "admin", "edit", "report", "dev"];
pub const K: usize = KINDS.len();

/// Thresholds for the over-N counts, in milliseconds.
pub const OVER: [f64; 4] = [50.0, 100.0, 250.0, 500.0];

/// What one tick did besides its phases: commands by kind (count and time) and the periodic
/// jobs that ran. Reset at the start of each tick.
#[derive(Default, Clone)]
pub struct TickActs {
    pub count: [u32; K],
    pub ms: [f64; K],
    open: Option<(usize, Instant)>,
    /// Accounts in the 20 s save snapshot this tick (0: none).
    pub saved: u32,
    /// The full friends/clans refresh ran.
    pub social_full: bool,
    /// The ten-minute economy lines were built.
    pub econ: bool,
    /// Market statistics windows written.
    pub market: bool,
    /// Instances opened this tick (dungeons, realms), from the kernel's counters.
    pub opened: u32,
}

impl TickActs {
    pub fn begin(&mut self) {
        *self = TickActs::default();
    }

    /// A command of kind `k` starts now: the previous one (if any) ends here. Measuring from
    /// start to start means a command that leaves its branch early is still timed.
    pub fn start(&mut self, k: usize, now: Instant) {
        self.stop(now);
        self.count[k] += 1;
        self.open = Some((k, now));
    }

    pub fn stop(&mut self, now: Instant) {
        if let Some((k, t)) = self.open.take() {
            self.ms[k] += (now - t).as_secs_f64() * 1000.0;
        }
    }

    /// "join 3 (41 ms), action 12 (0 ms); save 14 accounts, social refresh": the commands
    /// handled and the jobs that ran, for the slow-tick line.
    pub fn describe(&self) -> String {
        let mut parts: Vec<String> = (0..K).filter(|&k| self.count[k] > 0).map(|k| format!("{} {} ({:.0} ms)", KINDS[k], self.count[k], self.ms[k])).collect();
        if parts.is_empty() {
            parts.push("no commands".into());
        }
        let mut jobs = Vec::new();
        if self.saved > 0 {
            jobs.push(format!("save {} accounts", self.saved));
        }
        if self.social_full {
            jobs.push("social refresh".into());
        }
        if self.econ {
            jobs.push("economy lines".into());
        }
        if self.market {
            jobs.push("market stats".into());
        }
        if self.opened > 0 {
            jobs.push(format!("{} instances opened", self.opened));
        }
        if jobs.is_empty() {
            parts.join(", ")
        } else {
            format!("{}; {}", parts.join(", "), jobs.join(", "))
        }
    }
}

/// A histogram of milliseconds: 0.1 ms buckets to 10 ms, 1 ms to 100 ms, 10 ms to 1 s,
/// 100 ms to 10 s, then one bucket for anything longer. A percentile reads as the top of its
/// bucket (never above the true maximum), so it errs a bucket high, not low.
#[derive(Clone)]
pub struct Hist {
    counts: Vec<u64>,
    pub n: u64,
    pub max: f64,
    pub sum: f64,
}

impl Default for Hist {
    fn default() -> Self {
        Hist { counts: vec![0; Self::BUCKETS], n: 0, max: 0.0, sum: 0.0 }
    }
}

impl Hist {
    const BUCKETS: usize = 100 + 90 + 90 + 90 + 1;

    fn bucket(ms: f64) -> usize {
        let ms = ms.max(0.0);
        if ms < 10.0 {
            (ms * 10.0) as usize
        } else if ms < 100.0 {
            100 + (ms - 10.0) as usize
        } else if ms < 1000.0 {
            190 + ((ms - 100.0) / 10.0) as usize
        } else if ms < 10_000.0 {
            280 + ((ms - 1000.0) / 100.0) as usize
        } else {
            Self::BUCKETS - 1
        }
    }

    fn top(b: usize) -> f64 {
        match b {
            0..=99 => (b + 1) as f64 / 10.0,
            100..=189 => 10.0 + (b - 99) as f64,
            190..=279 => 100.0 + (b - 189) as f64 * 10.0,
            280..=369 => 1000.0 + (b - 279) as f64 * 100.0,
            _ => f64::INFINITY,
        }
    }

    pub fn add(&mut self, ms: f64) {
        self.counts[Self::bucket(ms).min(Self::BUCKETS - 1)] += 1;
        self.n += 1;
        self.max = self.max.max(ms);
        self.sum += ms;
    }

    /// The value at or under which a share `p` of the samples fall.
    pub fn pct(&self, p: f64) -> f64 {
        if self.n == 0 {
            return 0.0;
        }
        let want = ((self.n as f64 * p).ceil() as u64).max(1);
        let mut seen = 0;
        for (b, &c) in self.counts.iter().enumerate() {
            seen += c;
            if seen >= want {
                return Self::top(b).min(self.max);
            }
        }
        self.max
    }

    /// Samples at or over each of `OVER` (a tick of exactly 50.000 ms counts as over 50).
    /// Bucket edges sit on 50, 100, 250 and 500 ms, so these counts are exact.
    pub fn over(&self) -> [u64; 4] {
        let mut out = [0; 4];
        for (i, &t) in OVER.iter().enumerate() {
            let from = Self::bucket(t);
            out[i] = self.counts[from..].iter().sum();
        }
        out
    }

    fn mean(&self) -> f64 {
        if self.n == 0 { 0.0 } else { self.sum / self.n as f64 }
    }

    /// `{"p50":..,"p95":..,"p99":..,"p999":..,"max":..,"mean":..,"over50":..,..}`
    pub fn json(&self) -> String {
        let o = self.over();
        format!(
            "{{\"p50\":{:.2},\"p95\":{:.2},\"p99\":{:.2},\"p999\":{:.2},\"max\":{:.2},\"mean\":{:.3},\"over50\":{},\"over100\":{},\"over250\":{},\"over500\":{}}}",
            self.pct(0.5),
            self.pct(0.95),
            self.pct(0.99),
            self.pct(0.999),
            self.max,
            self.mean(),
            o[0],
            o[1],
            o[2],
            o[3]
        )
    }

    /// `p50 p95 p99 p999 max | >50 >100 >250 >500`, tab-separated, for the log line.
    pub fn cols(&self) -> String {
        let o = self.over();
        format!("{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{}\t{}\t{}\t{}", self.pct(0.5), self.pct(0.95), self.pct(0.99), self.pct(0.999), self.max, o[0], o[1], o[2], o[3])
    }
}

/// Tick timings over a span (since the start, or the current five minutes).
#[derive(Clone, Default)]
pub struct Span {
    pub work: Hist,
    pub gap: Hist,
    pub phase_sum: [f64; P],
    pub phase_max: [f64; P],
    pub kind_count: [u64; K],
    pub kind_ms: [f64; K],
    pub kind_max: [f64; K],
}

impl Span {
    pub fn add(&mut self, work: f64, gap: Option<f64>, phases: &[f64; P], acts: &TickActs) {
        self.work.add(work);
        if let Some(g) = gap {
            self.gap.add(g);
        }
        for i in 0..P {
            self.phase_sum[i] += phases[i];
            self.phase_max[i] = self.phase_max[i].max(phases[i]);
        }
        for k in 0..K {
            self.kind_count[k] += acts.count[k] as u64;
            self.kind_ms[k] += acts.ms[k];
            self.kind_max[k] = self.kind_max[k].max(acts.ms[k]);
        }
    }

    /// The phase whose worst tick was longest: where a stall in this span went.
    pub fn worst_phase(&self) -> (&'static str, f64) {
        let i = (0..P).max_by(|&a, &b| self.phase_max[a].total_cmp(&self.phase_max[b])).unwrap_or(0);
        (PHASES[i], self.phase_max[i])
    }

    /// For `/status`: `{"work":{..},"gap":{..},"phaseMaxMs":{..},"phaseMeanMs":{..}}`.
    pub fn json(&self) -> String {
        let n = self.work.n.max(1) as f64;
        let max: Vec<String> = (0..P).map(|i| format!("\"{}\":{:.2}", PHASES[i], self.phase_max[i])).collect();
        let mean: Vec<String> = (0..P).map(|i| format!("\"{}\":{:.3}", PHASES[i], self.phase_sum[i] / n)).collect();
        format!("{{\"ticks\":{},\"work\":{},\"gap\":{},\"phaseMaxMs\":{{{}}},\"phaseMeanMs\":{{{}}}}}", self.work.n, self.work.json(), self.gap.json(), max.join(","), mean.join(","))
    }

    /// Per-kind command totals over the span: `join 12/30.1/4.2` (count / total ms / worst
    /// tick's ms), only kinds that occurred.
    pub fn kinds(&self) -> String {
        let v: Vec<String> = (0..K).filter(|&k| self.kind_count[k] > 0).map(|k| format!("{} {}/{:.1}/{:.1}", KINDS[k], self.kind_count[k], self.kind_ms[k], self.kind_max[k])).collect();
        if v.is_empty() { "-".into() } else { v.join(", ") }
    }
}

/// The machine and the process, read from `/proc` (Linux; zeros elsewhere). Every read is of
/// a kernel-made file in memory: microseconds, no disk.
#[derive(Clone, Copy, Default, Debug)]
pub struct Sys {
    /// Whole-machine CPU jiffies: total, idle, iowait, steal.
    pub cpu_total: u64,
    pub cpu_idle: u64,
    pub cpu_iowait: u64,
    pub cpu_steal: u64,
    /// This process's CPU time, ms.
    pub proc_ms: u64,
    /// Pressure stall totals, microseconds: CPU some, IO some, IO full, memory some.
    pub psi_cpu: u64,
    pub psi_io: u64,
    pub psi_io_full: u64,
    pub psi_mem: u64,
    /// Involuntary context switches of the game thread (it was made to wait for a CPU).
    pub nvcsw: u64,
    /// Resident memory of this process, KB; memory available on the machine, KB.
    pub rss_kb: u64,
    pub avail_kb: u64,
    /// One-minute load average, hundredths.
    pub load100: u64,
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

fn psi_total(text: &str, kind: &str) -> u64 {
    text.lines().find(|l| l.starts_with(kind)).and_then(|l| l.split_whitespace().find_map(|w| w.strip_prefix("total="))).and_then(|v| v.parse().ok()).unwrap_or(0)
}

impl Sys {
    /// Read now, on the game thread (`/proc/thread-self` is the caller's own thread).
    pub fn now() -> Sys {
        let mut s = Sys::default();
        if let Some(line) = read("/proc/stat").lines().next() {
            let f: Vec<u64> = line.split_whitespace().skip(1).filter_map(|v| v.parse().ok()).collect();
            // user nice system idle iowait irq softirq steal (guest time is inside user)
            s.cpu_total = f.iter().take(8).sum();
            s.cpu_idle = f.get(3).copied().unwrap_or(0);
            s.cpu_iowait = f.get(4).copied().unwrap_or(0);
            s.cpu_steal = f.get(7).copied().unwrap_or(0);
        }
        let stat = read("/proc/self/stat");
        if let Some(rest) = stat.rsplit_once(')').map(|r| r.1) {
            let f: Vec<&str> = rest.split_whitespace().collect();
            let ticks = |i: usize| f.get(i).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
            s.proc_ms = (ticks(11) + ticks(12)) * 10;
            s.rss_kb = ticks(21) * 4;
        }
        let cpu = read("/proc/pressure/cpu");
        let io = read("/proc/pressure/io");
        let mem = read("/proc/pressure/memory");
        s.psi_cpu = psi_total(&cpu, "some");
        s.psi_io = psi_total(&io, "some");
        s.psi_io_full = psi_total(&io, "full");
        s.psi_mem = psi_total(&mem, "some");
        s.nvcsw = read("/proc/thread-self/status").lines().find_map(|l| l.strip_prefix("nonvoluntary_ctxt_switches:")).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
        s.avail_kb = read("/proc/meminfo").lines().find_map(|l| l.strip_prefix("MemAvailable:")).and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok()).unwrap_or(0);
        s.load100 = read("/proc/loadavg").split_whitespace().next().and_then(|v| v.parse::<f64>().ok()).map_or(0, |v| (v * 100.0) as u64);
        s
    }

    /// Since `before`, over `secs` of wall time: machine CPU busy / iowait / steal (% of all
    /// CPUs), this process's CPU (% of one CPU), and pressure stalls (% of the time).
    pub fn since(&self, before: &Sys, secs: f64) -> String {
        let dt = self.cpu_total.saturating_sub(before.cpu_total).max(1) as f64;
        let pct = |a: u64, b: u64| a.saturating_sub(b) as f64 / dt * 100.0;
        let busy = 100.0 - pct(self.cpu_idle + self.cpu_iowait, before.cpu_idle + before.cpu_iowait);
        let us = secs.max(0.001) * 1e6;
        let psi = |a: u64, b: u64| a.saturating_sub(b) as f64 / us * 100.0;
        format!(
            "{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{}\t{}\t{}\t{:.2}",
            busy,
            pct(self.cpu_iowait, before.cpu_iowait),
            pct(self.cpu_steal, before.cpu_steal),
            self.proc_ms.saturating_sub(before.proc_ms) as f64 / (secs.max(0.001) * 1000.0) * 100.0,
            psi(self.psi_cpu, before.psi_cpu),
            psi(self.psi_io, before.psi_io),
            psi(self.psi_io_full, before.psi_io_full),
            psi(self.psi_mem, before.psi_mem),
            self.nvcsw.saturating_sub(before.nvcsw),
            self.rss_kb / 1024,
            self.avail_kb / 1024,
            self.load100 as f64 / 100.0
        )
    }
}

/// The columns of `tickstats.log` (the header line of every fresh file).
pub const HEADER: &str = "unix\tbuild\tsecs\tticks\tplayers\tresidents\tmonsters\tconns\twork_p50\twork_p95\twork_p99\twork_p999\twork_max\twork_over50\twork_over100\twork_over250\twork_over500\tgap_p50\tgap_p95\tgap_p99\tgap_p999\tgap_max\tgap_over50\tgap_over100\tgap_over250\tgap_over500\tworst_phase\tworst_phase_ms\tphase_max_ms(input/sim/brains/frame/status/social/save/logs/handover)\tsnaps_skipped\tkicked\tout_kbps\tcpu_busy_pct\tiowait_pct\tsteal_pct\tproc_cpu_pct\tpsi_cpu_pct\tpsi_io_pct\tpsi_io_full_pct\tpsi_mem_pct\tgame_thread_preempted\trss_mb\tmem_avail_mb\tload1\tcommands(count/total ms/worst tick ms)";

/// Counts a line needs from outside the loop's timings.
pub struct LineCtx<'a> {
    pub unix: u64,
    pub build: &'a str,
    pub secs: f64,
    pub players: usize,
    pub residents: usize,
    pub monsters: usize,
    pub conns: u64,
    pub skipped: u64,
    pub kicked: u64,
    pub out_kbps: f64,
}

/// One `tickstats.log` line for a span.
pub fn line(span: &Span, ctx: &LineCtx, sys_now: &Sys, sys_before: &Sys) -> String {
    let (wp, wms) = span.worst_phase();
    let phase_max: Vec<String> = span.phase_max.iter().map(|m| format!("{m:.1}")).collect();
    format!(
        "{}\t{}\t{:.0}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.1}\t{}\t{}\t{}\t{:.1}\t{}\t{}\n",
        ctx.unix,
        if ctx.build.is_empty() { "local" } else { &ctx.build[..ctx.build.len().min(7)] },
        ctx.secs,
        span.work.n,
        ctx.players,
        ctx.residents,
        ctx.monsters,
        ctx.conns,
        span.work.cols(),
        span.gap.cols(),
        wp,
        wms,
        phase_max.join("/"),
        ctx.skipped,
        ctx.kicked,
        ctx.out_kbps,
        sys_now.since(sys_before, ctx.secs),
        span.kinds()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_and_over_counts_are_exact_at_the_thresholds() {
        let mut h = Hist::default();
        for _ in 0..990 {
            h.add(4.0);
        }
        for ms in [50.0, 50.5, 99.0, 100.5, 120.0, 249.0, 251.0, 400.0, 600.0, 1200.0] {
            h.add(ms);
        }
        // 1,000 samples: 990 at 4 ms, then 10 slow ones.
        assert!((h.pct(0.5) - 4.1).abs() < 1e-9, "p50 {}", h.pct(0.5));
        assert!((h.pct(0.99) - 4.1).abs() < 1e-9);
        // The 999th sample is 600 ms: the top of its 10 ms bucket.
        assert_eq!(h.pct(0.999), 610.0);
        assert_eq!(h.max, 1200.0);
        // 50 and up = 10; 100 and up = 7; 250 and up: 251, 400, 600, 1200 = 4; 500 and
        // up: 600, 1200 = 2 (249 is under 250, 99 under 100).
        assert_eq!(h.over(), [10, 7, 4, 2]);
    }

    #[test]
    fn a_command_is_timed_from_its_start_to_the_next() {
        let mut a = TickActs::default();
        let t = Instant::now();
        a.start(1, t);
        a.start(5, t + std::time::Duration::from_millis(30));
        a.stop(t + std::time::Duration::from_millis(31));
        assert_eq!(a.count[1], 1);
        assert!((a.ms[1] - 30.0).abs() < 0.01 && (a.ms[5] - 1.0).abs() < 0.01);
        assert!(a.describe().starts_with("join 1 (30 ms), action 1 (1 ms)"), "{}", a.describe());
    }

    #[test]
    fn the_log_line_matches_the_header() {
        let mut s = Span::default();
        s.add(3.0, Some(33.0), &[1.0; P], &TickActs::default());
        let ctx = LineCtx { unix: 1, build: "abcdef0123", secs: 300.0, players: 2, residents: 150, monsters: 9, conns: 2, skipped: 0, kicked: 0, out_kbps: 1.0 };
        let l = line(&s, &ctx, &Sys::default(), &Sys::default());
        assert_eq!(l.trim_end().split('\t').count(), HEADER.split('\t').count(), "{l}");
        assert!(!l.contains("abcdef0123"), "build shortened");
    }
}
