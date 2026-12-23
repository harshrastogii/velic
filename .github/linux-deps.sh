#!/bin/bash
# What Velic needs to build and run its tests on Ubuntu.
set -euo pipefail
sudo apt-get update -qq
sudo apt-get install -y -qq --no-install-recommends \
  pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev libxkbcommon-x11-0 \
  libgl1 libgl1-mesa-dri libegl1 libx11-6 libxcursor1 libxi6 libxrandr2 \
  libva-dev libdrm-dev libegl-dev libpulse-dev libfribidi-dev libharfbuzz-dev libfreetype-dev libfontconfig-dev zlib1g-dev python3-venv git \
  xvfb xauth patchelf rpm curl file desktop-file-utils "$@"
