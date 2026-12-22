def fee(kind: str) -> str:
    if kind == "card":
        return "2%"
    if kind == "paypal":
        return "3%"
    raise ValueError(kind)


def label(kind: str) -> str:
    if kind == "card":
        return "Card"
    if kind == "paypal":
        return "PayPal"
    raise ValueError(kind)


def icon(kind: str) -> str:
    if kind == "card":
        return "card.svg"
    if kind == "paypal":
        return "paypal.svg"
    raise ValueError(kind)
