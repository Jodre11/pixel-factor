# Try it: the Keycloak demo

A walkthrough for trying pixel-factor by hand: sign in to a local Keycloak with a one-time code, then a tap sequence. It takes about ten minutes. For how the demo is built, see [keycloak.md](keycloak.md#demo).

Everything in the demo is public: the one-time code secrets are committed and the pepper is the development one. Never use it for a real account.

## What you need

- Docker, running.
- An authenticator app on your phone (Google Authenticator, Microsoft Authenticator, 1Password, Authy and so on), or `oathtool` in a terminal. No server is needed: Keycloak checks the code itself.
- Optional: `qrencode` (`brew install qrencode`, or `apt install qrencode`). With it, the demo prints a QR code to scan instead of a secret to type.

## Start it

```
make demo
```

The first run builds the plugin and the service image and takes a few minutes. It then prints the login address, the username `demo`, the one-time code secret and, with `qrencode`, a QR code. Add the secret to your authenticator app: scan the QR code, or enter the secret by hand as a time-based code (SHA-1, 6 digits, 30 seconds). From a terminal instead:

```
oathtool --totp -b OB2WE3DJMMWWIZLNN4WW65DQFVXG65BNMEWXGZLDOJSXI
```

## First sign-in: choose a sequence

1. Open http://127.0.0.1:8080/realms/demo/account/.
2. Enter the username `demo`, then the current code from your app.
3. Choose a tap sequence on the image: at least five distinct points, in order. Undo and Clear fix mistakes. A warning appears if two points are too close together to tell apart.
4. Repeat the same sequence to confirm it. A mismatch discards it and you choose again.
5. You land on the account page, showing "Personal info". You are signed in.

## Sign in again

Sign out from the menu at the top right, then sign in: username, code, then your sequence. Things to try:

| Try | Expect |
|---|---|
| Each tap slightly off its point | Accepted. Each point has a tolerance around it. |
| One point wrong, or the right points in the wrong order | Refused, with no hint of which tap was wrong. |
| Five wrong sequences in a row | Locked for a minute, doubling with each further failure up to an hour. While locked, even the right sequence is refused. |
| Choose a new sequence | Account page, "Account security", then "Signing in". It asks for a fresh one-time code first. |

## On a phone

```
make demo-tunnel
```

As `make demo`, but also reachable at a temporary public `https://*.trycloudflare.com` address, so you can enrol on a desktop and sign in on a phone. Anyone with the address can sign in as `demo`, so stop it as soon as you are done. Details in [keycloak.md](keycloak.md#on-a-phone-or-for-someone-else).

## Stop it

```
make demo-stop
```

Stops the demo and deletes its data, including enrolled sequences. The next `make demo` starts fresh.

## If something goes wrong

| Symptom | Cause and fix |
|---|---|
| The one-time code is refused | The phone's clock is off, or that code was already used: Keycloak accepts each code once. Wait for the next one. |
| The account page says "Something went wrong" | A demo started from a checkout older than pull request #51, whose users had no roles. Update, then `make demo-stop` and `make demo`. |
| Locked out | Wait for the lock to pass, or `make demo-stop` and `make demo` to start over. |
| Port 8080 is in use | Another `make demo`, or another program, holds it. Stop that one first: `make demo` always uses port 8080. |
| The tap page does not appear after the code | Check the service's log: `docker logs pixel-factor-demo-service-1`. |

The automated version of this walkthrough is `make demo-smoke`, which CI runs on every pull request.
