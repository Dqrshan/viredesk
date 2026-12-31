# Security policy

## Supported versions

Security fixes go into the [latest release](https://github.com/Dqrshan/viredesk/releases/latest). Older versions are not patched.

## Report a vulnerability

Do not open a public issue. [Report it privately on GitHub](https://github.com/Dqrshan/viredesk/security/advisories/new), or email **hello@drshn.tech** with the subject `VireDesk security`.

Include what you can of:

- the affected version, operating system and component (desktop app, a relay, or the website)
- steps to reproduce, or a proof of concept
- what an attacker could do with it

You should get an acknowledgement within 7 days. Please give us time to release a fix before you publish details. We will credit you in the release notes if you want.

Test only against your own devices and relay. Do not access other people's sessions or disrupt the public relay.

## In scope

Examples include access or input without the host's approval, ways to defeat the end-to-end encryption or fingerprint check, and crashes or resource exhaustion that a peer or relay client can trigger.

The relay can see connection metadata such as client addresses, timing and packet sizes. This is expected, as described under [Session privacy](docs/building.md#session-privacy).
