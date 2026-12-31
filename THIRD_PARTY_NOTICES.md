# Third-Party Notices

## Public Economic Data Sources

Tax brackets, capital gains thresholds, standard deductions, SALT caps, and Social Security wage bases in `lifesim/tax_tables.py` are statutory US federal figures published by the IRS (Rev. Proc. 2024-40 and Rev. Proc. 2025-32) and SSA, which carry no copyright license.

## Runtime Libraries

TimeIsMoneySim bundles and uses the following third-party open-source packages at runtime:

| Package | Version | License | Source URL |
| :--- | :--- | :--- | :--- |
| `annotated-types` | 0.8.0 | MIT | https://github.com/annotated-types/annotated-types |
| `contourpy` | 1.4.0 | BSD-3-Clause | https://github.com/contourpy/contourpy |
| `cycler` | 0.12.1 | BSD-3-Clause | https://matplotlib.org/cycler/ |
| `fonttools` | 4.61.1 | MIT | https://github.com/fonttools/fonttools |
| `kiwisolver` | 1.5.0 | BSD-3-Clause | https://github.com/nucleic/kiwi |
| `matplotlib` | 3.10.8 | PSF-based | https://matplotlib.org |
| `numpy` | 2.4.2 | BSD-3-Clause | https://numpy.org |
| `packaging` | 26.0 | Apache-2.0 or BSD-2-Clause | https://github.com/pypa/packaging |
| `pandas` | 3.0.1 | BSD-3-Clause | https://pandas.pydata.org |
| `pillow` | 12.1.1 | MIT-CMU | https://python-pillow.org |
| `pydantic` | 2.14.4 | MIT | https://github.com/pydantic/pydantic |
| `pydantic_core` | 2.50.5 | MIT | https://github.com/pydantic/pydantic-core |
| `pyparsing` | 3.3.3 | MIT | https://github.com/pyparsing/pyparsing/ |
| `python-dateutil` | 4.0.0 | BSD-3-Clause | https://github.com/dateutil/dateutil |
| `PyYAML` | 6.0.4 | MIT | https://pyyaml.org/ |
| `six` | 1.17.0 | MIT | https://github.com/benjaminp/six |
| `typing-inspection` | 0.4.5 | MIT | https://github.com/pydantic/typing-inspection |
| `typing_extensions` | 4.16.0 | PSF-2.0 | https://github.com/python/typing_extensions |
| `tzdata` | 2026.6 | Apache-2.0 | https://github.com/python/tzdata |

Standalone executable builds also bundle:
- **Python 3.13 runtime** (`PSF-2.0`)
- **Matplotlib bundled fonts** (`DejaVu`: Bitstream Vera License; `STIX`: SIL Open Font License 1.1)

## Related Documentation

- [Project Overview](README.md)
- [User Guide](docs/USER_GUIDE.md)
- [Developer Guide](docs/DEVELOPMENT.md)
- [Security Policy](SECURITY.md)
- [MIT License](LICENSE)
