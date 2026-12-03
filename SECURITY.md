# Security policy

Dryverpunk runs inside the Cyberpunk 2077 process. It hooks game functions, writes game memory and drives a force-feedback motor in a wheel you hold. A bug can crash the game. It can also leave a force on the wheel, which is why the [safety rules](docs/design/ffb/safety.md) exist.

## Reporting a vulnerability

Report it privately through [GitHub's security advisories](https://github.com/adam-huganir/dryverpunk/security/advisories/new). Don't open a public issue. Include the Dryverpunk and game versions and the steps to reproduce.

Relevant reports include:

- anything that lets a file, a save, another mod or a network peer run code through Dryverpunk;
- a way the force feedback can stay on or run away past the safety gate, such as in a menu, while paused, out of focus or after the game stops updating.

Only the latest release is supported.
