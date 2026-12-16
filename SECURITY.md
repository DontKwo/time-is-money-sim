# Security Policy

## Supported Versions & Official Releases

| Version / Branch | Supported | Notes |
| :--- | :--- | :--- |
| `main` (Latest `vX.Y.Z` Release) | Yes | Actively maintained official release stream |
| Forks, Mirrors, and Older Tags | No | Unverified and unsupported |

Official executables are distributed exclusively from the primary `DontKwo/time-is-money-sim` repository on GitHub (`main` branch and official [Releases](https://github.com/DontKwo/time-is-money-sim/releases/latest)).

- **Fork Safety Warning**: Do **not** download or run executables from forked repositories or third-party mirrors unless you have verified the source code yourself and confirmed they contain no malware. Only `DontKwo/time-is-money-sim` `main` builds are maintained by the author.
- **OS Security Prompts**: Because TimeIsMoneySim is published independently without paid commercial code-signing certificates, Windows SmartScreen and macOS Gatekeeper may warn that the download is unrecognized or potentially unsafe. Review [Desktop Installation Guide](docs/INSTALLATION.md) and bypass security prompts strictly at your own discretion.

## Loopback Server Scope

The desktop application runs a local HTTP server bound strictly to loopback (`127.0.0.1`) on an ephemeral port, refuses requests whose `Host` or `Origin` is not loopback, enforces JSON content type and a 1 MB request cap on `POST` endpoints, and writes only application preferences and logs inside the per-user application data folder.

## Warranty & Financial Disclaimer

TimeIsMoneySim is an educational personal finance simulator. It does **not** provide financial, investment, tax, legal, or retirement advice. It is provided "AS IS" under the [MIT License](LICENSE), without warranty of any kind. The author assumes zero liability for financial decisions or damages arising from using this software. You use this software entirely at your own risk and discretion.

## Reporting a Vulnerability

If you discover a security issue in `DontKwo/time-is-money-sim`:

1. **Do not** disclose exploit details or credentials in a public GitHub Issue.
2. Open a [Private Vulnerability Report](https://github.com/DontKwo/time-is-money-sim/security/advisories/new) on GitHub (or contact `@DontKwo` via GitHub profile).
3. Include reproduction steps, operating system, and any suggested fix.

## Related Documentation

- [Project Overview](README.md)
- [User Guide](docs/USER_GUIDE.md)
- [Desktop Installation Guide](docs/INSTALLATION.md)
- [System Architecture](docs/ARCHITECTURE.md)
- [Developer Guide](docs/DEVELOPMENT.md)
- [License](LICENSE)
