#!/bin/bash
# t4g.micro (arm64, 1 GB): building with LTO needs swap; swap is removed before benchmarking.
set -eux
dnf install -y docker git
systemctl enable --now docker
fallocate -l 4G /swapfile && chmod 600 /swapfile && mkswap /swapfile && swapon /swapfile
git clone https://github.com/2u841r/actix-vs-axum-vs-rocket /opt/bench
cd /opt/bench
for a in axum-api actix-api rocket-api; do docker build -q --build-arg APP=$a -t $a . ; done
swapoff /swapfile && rm -f /swapfile
touch /opt/ready
