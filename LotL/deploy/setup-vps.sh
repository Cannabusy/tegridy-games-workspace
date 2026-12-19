#!/usr/bin/env bash
# One-time setup of a fresh Ubuntu 24.04 VPS for the LotL world server.
# Run as root:  bash setup-vps.sh
# Safe to run again. It:
#   - installs updates, nginx, rsync and the firewall
#   - creates the `lotl` user and /home/lotl/live (the running game; data/ holds the saves)
#   - installs the `lotl` systemd service (starts on boot, restarts on crash)
#   - serves client updates from /srv/lotl-updates on port 80 (the launcher downloads them)
#   - opens ports 22, 80, 443, 7777, 7778
#   - makes an SSH key that GitHub Actions uses to deploy, and prints it once
set -euo pipefail
[ "$(id -u)" = 0 ] || { echo "Run this as root."; exit 1; }

export DEBIAN_FRONTEND=noninteractive
apt-get update -q
apt-get upgrade -yq -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold
apt-get install -yq nginx rsync ufw unattended-upgrades

id lotl >/dev/null 2>&1 || adduser --disabled-password --gecos "" lotl
install -d -o lotl -g lotl /home/lotl/live /home/lotl/live/data /home/lotl/backups /srv/lotl-updates

cat > /etc/systemd/system/lotl.service <<'UNIT'
[Unit]
Description=Land of the Lost world server
After=network-online.target
Wants=network-online.target
ConditionPathExists=/home/lotl/live/server

[Service]
User=lotl
WorkingDirectory=/home/lotl/live
ExecStart=/home/lotl/live/server --seats 150 --mature
Restart=always
RestartSec=5
LimitNOFILE=65535

[Install]
WantedBy=multi-user.target
UNIT
systemctl daemon-reload
systemctl enable lotl

# Deploys from GitHub Actions log in as lotl and may restart only the game.
echo 'lotl ALL=(root) NOPASSWD: /usr/bin/systemctl restart lotl' > /etc/sudoers.d/lotl
chmod 440 /etc/sudoers.d/lotl

cat > /etc/nginx/sites-available/lotl <<'NGX'
server {
    listen 80 default_server;
    listen [::]:80 default_server;
    server_name _;
    root /srv/lotl-updates;
    autoindex off;
    location / { try_files $uri =404; }
    location ~ manifest\.json$ { add_header Cache-Control "no-cache"; }
}
NGX
ln -sf /etc/nginx/sites-available/lotl /etc/nginx/sites-enabled/lotl
rm -f /etc/nginx/sites-enabled/default
nginx -t && systemctl reload nginx

ufw allow OpenSSH
ufw allow 80/tcp
ufw allow 443/tcp
ufw allow 7777/tcp
ufw allow 7778/tcp
ufw --force enable

# Daily save backup: installed by every release in the lotl crontab (05:05, LotL/deploy/backup.sh:
# the account store copied under its lock, restore-checked, the 2 newest kept; SEC-13). Until the
# first release has put backup.sh in place this plain tar runs instead; once it is there the tar
# steps aside, so there is one backup a day either way.
cat > /etc/cron.d/lotl-backup <<'CRON'
0 5 * * * lotl [ -x /home/lotl/live/backup.sh ] || (tar czf /home/lotl/backups/data-$(date +\%F).tgz -C /home/lotl/live data && (ls -1t /home/lotl/backups/data-*.tgz | tail -n +3 | xargs -r rm -f --))
CRON

KEY=/home/lotl/.ssh/github_deploy
if [ ! -f "$KEY" ]; then
    install -d -m 700 -o lotl -g lotl /home/lotl/.ssh
    sudo -u lotl ssh-keygen -q -t ed25519 -N "" -C "github-actions-deploy" -f "$KEY"
    cat "$KEY.pub" >> /home/lotl/.ssh/authorized_keys
    chown lotl:lotl /home/lotl/.ssh/authorized_keys
    chmod 600 /home/lotl/.ssh/authorized_keys
    echo
    echo "=== Copy everything between the lines into GitHub secret VPS_SSH_KEY ==="
    echo "-----------------------------------------------------------------------"
    cat "$KEY"
    echo "-----------------------------------------------------------------------"
fi
echo
echo "VPS ready. The game starts after the first deploy from GitHub Actions."
echo "Server host key for GitHub secret VPS_KNOWN_HOSTS:"
ssh-keyscan -t ed25519 localhost 2>/dev/null | sed "s/^localhost/$(hostname -I | cut -d" " -f1)/"
