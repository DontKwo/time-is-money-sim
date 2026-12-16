from datetime import date
from typing import Dict, Any

def _post_premium(
    name: str,
    premium_cents: int,
    current_date: date,
    balances: Dict[str, int],
    ledger: Any,
    account: str,
) -> int:
    balances[account] = balances.get(account, 0) - premium_cents
    ledger.append(current_date, f"{name} Premium", -premium_cents, account, balances[account])
    return premium_cents


class _MonthlyPolicy:
    def __init__(self, name: str, monthly_premium: float) -> None:
        self.name: str = name
        self.monthly_premium_cents: int = int(round(monthly_premium * 100.0))

    def deduct_premium(
        self,
        current_date: date,
        balances: Dict[str, int],
        ledger: Any,
        account: str = "checking",
    ) -> int:
        return _post_premium(self.name, self.monthly_premium_cents, current_date, balances, ledger, account)


class TermLifePolicy(_MonthlyPolicy):
    def __init__(self, name: str, monthly_premium: float, death_benefit: float) -> None:
        super().__init__(name, monthly_premium)
        self.death_benefit_cents: int = int(round(death_benefit * 100.0))

    def payout_death_benefit(
        self,
        current_date: date,
        balances: Dict[str, int],
        ledger: Any,
        account: str = "checking",
    ) -> int:
        benefit_cents: int = self.death_benefit_cents
        balances[account] = balances.get(account, 0) + benefit_cents
        ledger.append(current_date, f"{self.name} Death Benefit", benefit_cents, account, balances[account])
        return benefit_cents


class DisabilityPolicy(_MonthlyPolicy):
    def __init__(self, name: str, monthly_premium: float, monthly_benefit: float) -> None:
        super().__init__(name, monthly_premium)
        self.monthly_benefit_cents: int = int(round(monthly_benefit * 100.0))

    def payout_disability_benefit(
        self,
        current_date: date,
        balances: Dict[str, int],
        ledger: Any,
        account: str = "checking",
    ) -> int:
        benefit_cents: int = self.monthly_benefit_cents
        balances[account] = balances.get(account, 0) + benefit_cents
        ledger.append(current_date, f"{self.name} Disability Benefit", benefit_cents, account, balances[account])
        return benefit_cents
