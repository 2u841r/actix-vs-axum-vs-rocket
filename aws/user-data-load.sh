#!/bin/bash
set -eux
curl -fsSL -o /usr/local/bin/oha https://github.com/hatoo/oha/releases/download/v1.16.0/oha-linux-amd64
chmod +x /usr/local/bin/oha
/usr/local/bin/oha --version
touch /opt/ready
