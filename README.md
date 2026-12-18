<p align="center">
  <img src="assets/logo.png" alt="TimeIsMoneySim Logo" width="240" />
</p>

# TimeIsMoneySim

**See your money day by day, years ahead, on your own computer.**

[![Release](https://img.shields.io/github/v/release/DontKwo/time-is-money-sim?style=flat-square)](https://github.com/DontKwo/time-is-money-sim/releases/latest) [![CI](https://img.shields.io/github/actions/workflow/status/DontKwo/time-is-money-sim/ci.yml?branch=main&style=flat-square)](https://github.com/DontKwo/time-is-money-sim/actions/workflows/ci.yml) [![License: MIT](https://img.shields.io/github/license/DontKwo/time-is-money-sim?style=flat-square)](LICENSE) ![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20Android%20%7C%20Web-informational?style=flat-square)

Yearly calculators and spreadsheets hide what happens between paydays. TimeIsMoneySim steps through every calendar day, so paychecks, bills, card statements, loan payments, 401(k) rules and US federal taxes land on the dates they truly would across Desktop, Android, and Web.

**[Try it live in your browser](https://dontkwo.github.io/time-is-money-sim/)**, nothing to install.

---

## Download

| Platform | Download | How to Install |
| :--- | :--- | :--- |
| **Windows** | [TimeIsMoneySim-Windows.exe](https://github.com/DontKwo/time-is-money-sim/releases/latest/download/TimeIsMoneySim-Windows.exe) | [Windows Install Steps](docs/INSTALLATION.md#windows) |
| **macOS** | [TimeIsMoneySim-macOS.zip](https://github.com/DontKwo/time-is-money-sim/releases/latest/download/TimeIsMoneySim-macOS.zip) | [macOS Install Steps](docs/INSTALLATION.md#macos) |
| **Linux** | [TimeIsMoneySim-Linux.tar.gz](https://github.com/DontKwo/time-is-money-sim/releases/latest/download/TimeIsMoneySim-Linux.tar.gz) | [Linux Install Steps](docs/INSTALLATION.md#linux) |
| **Android** | [TimeIsMoneySim-Android.apk](https://github.com/DontKwo/time-is-money-sim/releases/latest/download/TimeIsMoneySim-Android.apk) | [Android APK Guide](docs/APK_INSTALLATION.md) |

Python users can [run it with uv](docs/UV_INSTALLATION.md) instead. Browse release notes on [All Releases](https://github.com/DontKwo/time-is-money-sim/releases/latest).

---

## Screenshots

<p align="center">
  <img src="assets/screenshots/hero.png" alt="Monte Carlo range of outcomes for the Coast FIRE template" width="760" />
</p>
<p align="center">
  <img src="assets/screenshots/01_dashboard_dark.png" alt="Dashboard with net worth, cash flow and the daily ledger" width="760" />
</p>

---

## How to Use

1. Download the app for your computer from the table above and open it.
2. Pick a template such as Coast FIRE or New Grad Debt Payoff and click Run.
3. Open Monte Carlo, Sensitivity or Compare to test the plan against other outcomes.
4. Open Scenario Studio to enter your own accounts, pay and bills, then export the scenario or the ledger.

---

## Key Features

- Daily engine in exact cents. Every paycheck, bill, transfer and interest posting is a ledger row you can export.
- Paychecks with 401(k), HSA, FSA and employer match, plus credit cards, loans and mortgages.
- US federal income tax by filing status, with the tax year shown on screen.
- Monte Carlo, sensitivity analysis and side-by-side comparison of plans.
- Scenarios are plain YAML files, and a command-line tool runs them in scripts.

---

## How It Compares

| | TimeIsMoneySim | ProjectionLab | cFIREsim |
| :--- | :--- | :--- | :--- |
| Where it runs | Your computer, offline | Web app | Web app |
| Price | Free | Free tier and paid plans | Free |
| Historical market backtesting | Not yet | Yes | Yes |

Checked against each project's own documentation on 2026-12-15.

---

## Roadmap

- State income tax presets ([#6](https://github.com/DontKwo/time-is-money-sim/issues/6))
- Results in today's dollars in the app ([#7](https://github.com/DontKwo/time-is-money-sim/issues/7))
- Historical market backtesting ([#8](https://github.com/DontKwo/time-is-money-sim/issues/8))

---

## Documentation

### User Documentation
- [User Guide](docs/USER_GUIDE.md)
- [Desktop Installation Guide](docs/INSTALLATION.md)
- [Android APK Installation Guide](docs/APK_INSTALLATION.md)
- [Scenario File Reference](docs/CONFIG_REFERENCE.md)
- [Frequently Asked Questions](docs/FAQ.md)

### Developer Documentation
- [Developer Guide](docs/DEVELOPMENT.md)
- [Developer uv Installation](docs/UV_INSTALLATION.md)
- [Contributing](.github/CONTRIBUTING.md)
- [Changelog](docs/CHANGELOG.md)

### AI & Technical Documentation
- [AI Agent Rules](AGENTS.md)
- [System Architecture](docs/ARCHITECTURE.md)

### Legal & Security Policies
- [Security Policy](SECURITY.md)
- [Third-Party Notices](THIRD_PARTY_NOTICES.md)
- [MIT License](LICENSE)

---

## Acknowledgement

Free and open source. If you use this code in a project, or build on a modified version, a credit to [DontKwo on GitHub](https://github.com/DontKwo) is much appreciated.

---

## Safety & Disclaimers

- **Not Financial Advice**: TimeIsMoneySim is a calculator for learning and planning. It covers US federal rules only, simplifies many of them, and can be wrong. It is not financial, tax or investment advice. Check important decisions with a qualified professional.
- **Official `main` Releases Only**: Only download executables from [DontKwo/time-is-money-sim](https://github.com/DontKwo/time-is-money-sim/releases/latest) (`main` branch). Never download forked builds unless you have verified they contain no malware; only official `main` releases are maintained by the author, and I make no promises.
- **OS Security Warnings**: Windows SmartScreen and macOS Gatekeeper may flag unsigned open-source builds as unrecognized or potentially unsafe. Bypassing prompts is strictly at your own discretion; see [Desktop Installation Guide](docs/INSTALLATION.md).
- **AS-IS Disclaimer**: Provided "AS IS" under the [MIT License](LICENSE) with zero warranty or liability. Use at your own risk.
