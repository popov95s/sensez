from dataclasses import dataclass


@dataclass(frozen=True)
class PaymentMethod:
    fee: str
    label: str
    icon: str


CARD = PaymentMethod(fee="2%", label="Card", icon="card.svg")
PAYPAL = PaymentMethod(fee="3%", label="PayPal", icon="paypal.svg")


def payment_method(kind: str) -> PaymentMethod:
    if kind == "card":
        return CARD
    if kind == "paypal":
        return PAYPAL
    raise ValueError(kind)
