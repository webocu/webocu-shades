# Security Policy

## Supported versions

Only the latest release receives fixes.

## Reporting a vulnerability

Please do **not** open a public issue for a security problem.

Use GitHub's private vulnerability reporting instead: open the **Security** tab of this repository and choose **Report a vulnerability**. Describe the problem, the version, the TV model and firmware if relevant, and the steps to reproduce it. You will get an answer as soon as the maintainer can read the report.

## What matters here

- On a rooted TV the app asks the Homebrew Channel to run commands as root when the TV refuses the
  app itself: `luna-send` with the energy saving's requests, and `pkg/scripts/autostart.sh on|off|status`
  for Start with TV.
- `autostart.sh on` links a copy of itself into `/var/lib/webosbrew/init.d`, so it runs as root at
  every boot, and its daemon launches the app. A flaw that lets another app, another device on the
  network or untrusted input (the app's settings file, an app id) drive those commands or that daemon
  is in scope.
- The Makefile reaches a rooted TV over ssh as root, with your keys or `TV_PASS` (handed to sshpass
  through the environment). The default password of the webosbrew root image (`alpine`) is a public
  default of that image, not a secret of this project. Change it on your TV if it is reachable from a
  network you do not trust.
