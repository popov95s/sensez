type PaymentKind = "card" | "paypal";

const card = { fee: "2%", label: "Card", icon: "card.svg" };
const paypal = { fee: "3%", label: "PayPal", icon: "paypal.svg" };

export function paymentMethod(kind: PaymentKind) {
  switch (kind) {
    case "card":
      return card;
    case "paypal":
      return paypal;
  }
}
