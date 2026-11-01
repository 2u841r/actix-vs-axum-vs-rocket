#!/bin/bash
set -eux
dnf install -y docker git
systemctl enable --now docker
git clone https://github.com/2u841r/actix-vs-axum-vs-rocket /opt/bench
cd /opt/bench
for a in axum-api actix-api rocket-api; do docker build -q --build-arg APP=$a -t $a . ; done
touch /opt/ready
