type PaymentKind = "card" | "paypal";

export function fee(kind: PaymentKind): string {
  switch (kind) {
    case "card":
      return "2%";
    case "paypal":
      return "3%";
  }
}

export function label(kind: PaymentKind): string {
  switch (kind) {
    case "card":
      return "Card";
    case "paypal":
      return "PayPal";
  }
}

export function icon(kind: PaymentKind): string {
  switch (kind) {
    case "card":
      return "card.svg";
    case "paypal":
      return "paypal.svg";
  }
}
