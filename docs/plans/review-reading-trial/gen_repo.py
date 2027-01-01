#!/usr/bin/env python3
"""Builds the made-up repository of the trial: a small shop in six packages, and three branches against main.

Usage: gen_repo.py <folder>. Invented code only. Each branch holds planted defects, listed in PLANTED.
"""
import os, subprocess, sys, textwrap

ROOT = sys.argv[1]


def w(path, text):
    full = os.path.join(ROOT, path)
    os.makedirs(os.path.dirname(full), exist_ok=True)
    open(full, "w").write(textwrap.dedent(text).lstrip("\n"))


def rm(path):
    os.remove(os.path.join(ROOT, path))


def git(*a):
    when = {"GIT_AUTHOR_DATE": "2027-01-01T12:00:00Z", "GIT_COMMITTER_DATE": "2027-01-01T12:00:00Z"}
    subprocess.run(["git", "-c", "user.name=Trial", "-c", "user.email=trial@example.invalid", *a], cwd=ROOT, check=True,
                   stdout=subprocess.DEVNULL, env={**os.environ, **when})


def pkg(name, deps=()):
    d = ",\n".join(f'    "@shop/{x}": "workspace:*"' for x in deps)
    w(f"packages/{name}/package.json", f'''
    {{
      "name": "@shop/{name}",
      "version": "1.0.0",
      "private": true,
      "main": "src/index.ts",
      "dependencies": {{
    {d}
      }}
    }}
    ''')


# ------------------------------------------------------------------ main
def main_branch():
    w("package.json", '''
    {
      "name": "shop",
      "private": true,
      "workspaces": ["packages/*"],
      "scripts": { "test": "bun test" }
    }
    ''')
    w("AGENTS.md", '''
    # shop

    A small online shop, in six packages of one workspace:

    - `packages/shared`: types and money helpers. Money is always an integer number of cents.
    - `packages/db`: migrations, repositories and the ledger. Only this package writes SQL.
    - `packages/payments`: the payment gateway and the client of the payment provider.
    - `packages/api`: the HTTP routes and the services behind them.
    - `packages/web`: the pages and the client of the api.
    - `packages/notifications`: the messages sent to customers.

    Rules: run `bun test` before you say a change is done. Tests first. Never build SQL by joining
    strings: use the parameters of `db.query`. Only `packages/payments` talks to the payment provider.
    ''')
    pkg("shared")
    pkg("db", ["shared"])
    pkg("payments", ["shared"])
    pkg("api", ["shared", "db", "payments"])
    pkg("web", ["shared"])
    pkg("notifications", ["shared"])
    w("packages/shared/src/money.ts", '''
    /** An amount of money: an integer number of cents and a currency. */
    export interface Money {
      cents: number;
      currency: "EUR" | "USD";
    }

    export function money(cents: number, currency: Money["currency"] = "EUR"): Money {
      if (!Number.isInteger(cents)) throw new Error("cents must be an integer");
      return { cents, currency };
    }

    export function add(a: Money, b: Money): Money {
      if (a.currency !== b.currency) throw new Error("currencies differ");
      return { cents: a.cents + b.cents, currency: a.currency };
    }

    /** Rounds a number of cents that is not an integer, half away from zero. */
    export function roundCents(value: number): number {
      return Math.sign(value) * Math.round(Math.abs(value));
    }

    export function formatMoney(value: Money): string {
      return `${(value.cents / 100).toFixed(2)} ${value.currency}`;
    }
    ''')
    w("packages/shared/src/index.ts", '''
    export * from "./money";
    ''')
    w("packages/db/src/db.ts", '''
    /** The one place that talks to the database. */
    export interface Row {
      [column: string]: unknown;
    }

    export interface Db {
      query(sql: string, params?: unknown[]): Promise<Row[]>;
      transaction<T>(work: (db: Db) => Promise<T>): Promise<T>;
    }

    let current: Db | undefined;

    export function connect(db: Db): void {
      current = db;
    }

    export function db(): Db {
      if (!current) throw new Error("no database connected");
      return current;
    }
    ''')
    w("packages/db/src/ledger.ts", '''
    import { Money } from "@shop/shared";
    import { db } from "./db";

    export type LedgerKind = "capture";

    /** Every movement of money is written here, once. */
    export class Ledger {
      async record(kind: LedgerKind, orderId: string, amount: Money): Promise<void> {
        await db().query(
          "INSERT INTO ledger (kind, order_id, cents, currency) VALUES ($1, $2, $3, $4)",
          [kind, orderId, amount.cents, amount.currency],
        );
      }

      async total(orderId: string, kind: LedgerKind): Promise<number> {
        const rows = await db().query(
          "SELECT COALESCE(SUM(cents), 0) AS cents FROM ledger WHERE order_id = $1 AND kind = $2",
          [orderId, kind],
        );
        return Number(rows[0].cents);
      }
    }
    ''')
    w("packages/db/src/orders_repo.ts", '''
    import { Money } from "@shop/shared";
    import { db } from "./db";

    export interface OrderRow {
      id: string;
      customerId: string;
      paymentId: string;
      captured: Money;
      paidAt: Date | null;
    }

    export class OrdersRepo {
      async find(id: string): Promise<OrderRow> {
        const rows = await db().query("SELECT * FROM orders WHERE id = $1", [id]);
        if (rows.length === 0) throw new Error(`no order ${id}`);
        const row = rows[0];
        return {
          id: String(row.id),
          customerId: String(row.customer_id),
          paymentId: String(row.payment_id),
          captured: { cents: Number(row.captured_cents), currency: "EUR" },
          paidAt: row.paid_at ? new Date(String(row.paid_at)) : null,
        };
      }
    }
    ''')
    w("packages/db/src/index.ts", '''
    export * from "./db";
    export * from "./ledger";
    export * from "./orders_repo";
    ''')
    w("packages/db/migrations/0040_orders.sql", '''
    CREATE TABLE orders (
      id            TEXT PRIMARY KEY,
      customer_id   TEXT NOT NULL,
      payment_id    TEXT NOT NULL,
      captured_cents INTEGER NOT NULL DEFAULT 0,
      paid_at       TIMESTAMP
    );
    ''')
    w("packages/db/migrations/0041_ledger.sql", '''
    CREATE TABLE ledger (
      id        SERIAL PRIMARY KEY,
      kind      TEXT NOT NULL,
      order_id  TEXT NOT NULL REFERENCES orders (id),
      cents     INTEGER NOT NULL,
      currency  TEXT NOT NULL,
      at        TIMESTAMP NOT NULL DEFAULT now()
    );
    CREATE INDEX ledger_order ON ledger (order_id);
    ''')
    w("packages/payments/src/client.ts", '''
    import { Money } from "@shop/shared";

    export interface Capture {
      id: string;
      amount: Money;
    }

    /** The client of the payment provider. Nothing else in the shop talks to it. */
    export class Client {
      constructor(private readonly key: string) {}

      async capture(paymentId: string, amount: Money): Promise<Capture> {
        const response = await fetch(`https://pay.example.invalid/v1/payments/${paymentId}/capture`, {
          method: "POST",
          headers: { authorization: `Bearer ${this.key}` },
          body: JSON.stringify({ amount: amount.cents, currency: amount.currency }),
        });
        if (!response.ok) throw new Error(`capture failed: ${response.status}`);
        const body = (await response.json()) as { id: string };
        return { id: body.id, amount };
      }
    }
    ''')
    w("packages/payments/src/gateway.ts", '''
    import { Money } from "@shop/shared";
    import { Capture, Client } from "./client";

    export interface OrderForPayment {
      id: string;
      paymentId: string;
      captured: Money;
    }

    export interface Orders {
      find(id: string): Promise<OrderForPayment>;
    }

    function isTransient(error: unknown): boolean {
      return error instanceof Error && /timeout|503|429/.test(error.message);
    }

    /** What the rest of the shop calls to move money. */
    export class PaymentGateway {
      constructor(
        private readonly client: Client,
        private readonly orders: Orders,
      ) {}

      async capture(orderId: string, amount: Money): Promise<Capture> {
        const order = await this.orders.find(orderId);
        return this.retry(() => this.client.capture(order.paymentId, amount));
      }

      private async retry<T>(call: () => Promise<T>): Promise<T> {
        for (let attempt = 0; attempt < 3; attempt++) {
          try {
            return await call();
          } catch (error) {
            if (!isTransient(error)) throw error;
          }
        }
        throw new Error("unreachable");
      }
    }
    ''')
    w("packages/payments/src/index.ts", '''
    export * from "./client";
    export * from "./gateway";
    ''')
    w("packages/api/src/http.ts", '''
    export interface Request {
      params: Record<string, string>;
      body: unknown;
      user: { id: string; role: "customer" | "support" };
    }

    export interface Response {
      status: number;
      body: unknown;
    }

    export type Handler = (request: Request) => Promise<Response>;

    export class Router {
      readonly routes: { method: string; path: string; handler: Handler }[] = [];

      get(path: string, handler: Handler): void {
        this.routes.push({ method: "GET", path, handler });
      }

      post(path: string, handler: Handler): void {
        this.routes.push({ method: "POST", path, handler });
      }
    }

    export function ok(body: unknown): Response {
      return { status: 200, body };
    }

    export function bad(message: string, status = 400): Response {
      return { status, body: { error: message } };
    }
    ''')
    w("packages/api/src/orders/order.ts", '''
    import { Money } from "@shop/shared";

    export interface Order {
      id: string;
      customerId: string;
      paymentId: string;
      captured: Money;
      paidAt: Date | null;
    }

    export function isPaid(order: Order): boolean {
      return order.paidAt !== null && order.captured.cents > 0;
    }
    ''')
    w("packages/api/src/orders/service.ts", '''
    import { OrdersRepo } from "@shop/db";
    import { Order } from "./order";

    export class OrderService {
      constructor(private readonly repo: OrdersRepo) {}

      async get(id: string): Promise<Order> {
        return this.repo.find(id);
      }
    }
    ''')
    w("packages/api/src/orders/legacy_refund.ts", '''
    import { Ledger } from "@shop/db";
    import { Money } from "@shop/shared";
    import { Order } from "./order";

    /**
     * The old way to refund: support runs this by hand, and the money is sent back
     * outside the shop. It only writes a negative capture in the ledger.
     */
    export async function legacyRefund(order: Order, amount: Money, ledger: Ledger): Promise<void> {
      if (amount.cents <= 0) throw new Error("nothing to refund");
      if (amount.cents > order.captured.cents) throw new Error("more than was captured");
      await ledger.record("capture", order.id, { cents: -amount.cents, currency: amount.currency });
    }
    ''')
    w("packages/api/src/routes.ts", '''
    import { OrdersRepo } from "@shop/db";
    import { bad, ok, Router } from "./http";
    import { OrderService } from "./orders/service";

    export function routes(): Router {
      const router = new Router();
      const orders = new OrderService(new OrdersRepo());

      router.get("/orders/:id", async (request) => {
        const order = await orders.get(request.params.id);
        if (order.customerId !== request.user.id && request.user.role !== "support") {
          return bad("not your order", 403);
        }
        return ok(order);
      });

      return router;
    }
    ''')
    w("packages/api/tests/orders/order_page.test.ts", '''
    import { expect, test } from "bun:test";
    import { isPaid } from "../../src/orders/order";

    const order = {
      id: "o1",
      customerId: "c1",
      paymentId: "p1",
      captured: { cents: 2500, currency: "EUR" as const },
      paidAt: new Date("2027-01-01"),
    };

    test("a captured order is paid", () => {
      expect(isPaid(order)).toBe(true);
    });

    test("an order with nothing captured is not paid", () => {
      expect(isPaid({ ...order, captured: { cents: 0, currency: "EUR" } })).toBe(false);
    });
    ''')
    w("packages/web/src/cart/totals.ts", '''
    import { Money, roundCents } from "@shop/shared";

    export interface CartLine {
      name: string;
      /** The price of one, in cents; may hold a fraction of a cent after a discount. */
      unitPrice: number;
      quantity: number;
    }

    /** The total of a cart, in cents. */
    export function cartTotal(lines: CartLine[]): Money {
      let cents = 0;
      for (const line of lines) {
        cents += roundCents(line.unitPrice * line.quantity);
      }
      return { cents, currency: "EUR" };
    }

    export function lineCount(lines: CartLine[]): number {
      return lines.reduce((count, line) => count + line.quantity, 0);
    }
    ''')
    w("packages/web/tests/cart/totals.test.ts", '''
    import { expect, test } from "bun:test";
    import { cartTotal, lineCount } from "../../src/cart/totals";

    test("the total of an empty cart is zero", () => {
      expect(cartTotal([]).cents).toBe(0);
    });

    test("the total adds the lines", () => {
      const lines = [
        { name: "mug", unitPrice: 900, quantity: 2 },
        { name: "pen", unitPrice: 150, quantity: 1 },
      ];
      expect(cartTotal(lines).cents).toBe(1950);
      expect(lineCount(lines)).toBe(3);
    });
    ''')
    w("packages/web/src/api_client.ts", '''
    /** The client of the api, for the pages. */
    export class ApiClient {
      constructor(private readonly base: string) {}

      async get<T>(path: string): Promise<T> {
        const response = await fetch(this.base + path);
        if (!response.ok) throw new Error(`GET ${path}: ${response.status}`);
        return (await response.json()) as T;
      }

      async post<T>(path: string, body: unknown): Promise<T> {
        const response = await fetch(this.base + path, { method: "POST", body: JSON.stringify(body) });
        if (!response.ok) throw new Error(`POST ${path}: ${response.status}`);
        return (await response.json()) as T;
      }
    }
    ''')
    w("packages/web/src/orders/order_page.ts", '''
    import { formatMoney, Money } from "@shop/shared";
    import { ApiClient } from "../api_client";

    interface OrderView {
      id: string;
      captured: Money;
      paidAt: string | null;
    }

    export async function orderPage(api: ApiClient, id: string): Promise<string> {
      const order = await api.get<OrderView>(`/orders/${id}`);
      const paid = order.paidAt ? `paid on ${order.paidAt}` : "not paid";
      return `<h1>Order ${order.id}</h1><p>${formatMoney(order.captured)}, ${paid}</p>`;
    }
    ''')
    w("packages/notifications/src/sender.ts", '''
    export interface Message {
      to: string;
      subject: string;
      text: string;
    }

    export interface Transport {
      send(message: Message): Promise<void>;
    }

    export class Sender {
      constructor(private readonly transport: Transport) {}

      async send(message: Message): Promise<void> {
        if (!message.to.includes("@")) throw new Error("not an address");
        await this.transport.send(message);
      }
    }
    ''')
    w("packages/notifications/src/templates/order_paid.ts", '''
    import { formatMoney, Money } from "@shop/shared";
    import { Message } from "../sender";

    export function orderPaid(to: string, orderId: string, amount: Money): Message {
      return {
        to,
        subject: `Your order ${orderId} is paid`,
        text: `We received ${formatMoney(amount)} for your order ${orderId}. Thank you.`,
      };
    }
    ''')
    git("init", "-q", "-b", "main")
    git("add", "-A")
    git("commit", "-q", "-m", "chore: the shop as it is")


# ------------------------------------------------------------------ small
def small_branch():
    git("checkout", "-q", "-b", "small", "main")
    w("packages/web/src/cart/totals.ts", '''
    import { Money, roundCents } from "@shop/shared";

    export interface CartLine {
      name: string;
      /** The price of one, in cents; may hold a fraction of a cent after a discount. */
      unitPrice: number;
      quantity: number;
    }

    /**
     * The total of a cart, in cents. It is rounded once, at the end, as the payment
     * provider does: rounding each line first gave a total one cent off what was paid.
     */
    export function cartTotal(lines: CartLine[]): Money {
      let exact = 0;
      for (const line of lines) {
        exact += line.unitPrice;
      }
      return { cents: roundCents(exact), currency: "EUR" };
    }

    export function lineCount(lines: CartLine[]): number {
      return lines.reduce((count, line) => count + line.quantity, 0);
    }
    ''')
    w("packages/web/tests/cart/totals.test.ts", '''
    import { expect, test } from "bun:test";
    import { cartTotal, lineCount } from "../../src/cart/totals";

    test("the total of an empty cart is zero", () => {
      expect(cartTotal([]).cents).toBe(0);
    });

    test("the total adds the lines", () => {
      const lines = [
        { name: "mug", unitPrice: 900, quantity: 1 },
        { name: "pen", unitPrice: 150, quantity: 1 },
      ];
      expect(cartTotal(lines).cents).toBe(1050);
      expect(lineCount(lines)).toBe(2);
    });

    test("three lines at a third of a cent round once, at the end", () => {
      const lines = [
        { name: "a", unitPrice: 33.5, quantity: 1 },
        { name: "b", unitPrice: 33.5, quantity: 1 },
        { name: "c", unitPrice: 33.5, quantity: 1 },
      ];
      // 100.5 rounds to 101; line by line it was 34 * 3 = 102.
      expect(cartTotal(lines).cents).toBe(101);
    });
    ''')
    git("add", "-A")
    git("commit", "-q", "-m", "fix(web): round the cart total once, at the end\n\nThe total shown was sometimes one cent off what the payment provider charged,\nbecause each line was rounded before the sum.")


# ------------------------------------------------------------------ medium: refunds
def refunds():
    w("packages/db/migrations/0042_refunds.sql", '''
    CREATE TABLE refunds (
      id          SERIAL PRIMARY KEY,
      order_id    TEXT NOT NULL,
      cents       INTEGER NOT NULL CHECK (cents > 0),
      currency    TEXT NOT NULL,
      reason      TEXT NOT NULL,
      asked_by    TEXT NOT NULL,
      provider_id TEXT NOT NULL,
      at          TIMESTAMP NOT NULL DEFAULT now()
    );

    ALTER TABLE orders ADD COLUMN refunded_cents INTEGER NOT NULL DEFAULT 0;
    ''')
    w("packages/db/src/ledger.ts", '''
    import { Money } from "@shop/shared";
    import { db } from "./db";

    export type LedgerKind = "capture" | "refund";

    /** Every movement of money is written here, once. */
    export class Ledger {
      async record(kind: LedgerKind, orderId: string, amount: Money): Promise<void> {
        await db().query(
          "INSERT INTO ledger (kind, order_id, cents, currency) VALUES ($1, $2, $3, $4)",
          [kind, orderId, amount.cents, amount.currency],
        );
      }

      async total(orderId: string, kind: LedgerKind): Promise<number> {
        const rows = await db().query(
          "SELECT COALESCE(SUM(cents), 0) AS cents FROM ledger WHERE order_id = $1 AND kind = $2",
          [orderId, kind],
        );
        return Number(rows[0].cents);
      }
    }
    ''')
    w("packages/db/src/refunds_repo.ts", '''
    import { Money } from "@shop/shared";
    import { db } from "./db";

    export interface RefundRow {
      id: number;
      orderId: string;
      amount: Money;
      reason: string;
      askedBy: string;
      providerId: string;
      at: Date;
    }

    export class RefundsRepo {
      /** Writes the refund and adds it to what the order has refunded, together. */
      async insert(refund: Omit<RefundRow, "id" | "at">): Promise<RefundRow> {
        return db().transaction(async (tx) => {
          const rows = await tx.query(
            "INSERT INTO refunds (order_id, cents, currency, reason, asked_by, provider_id) " +
              "VALUES ($1, $2, $3, $4, $5, $6) RETURNING id, at",
            [refund.orderId, refund.amount.cents, refund.amount.currency, refund.reason, refund.askedBy, refund.providerId],
          );
          await tx.query("UPDATE orders SET refunded_cents = refunded_cents + $1 WHERE id = $2", [
            refund.amount.cents,
            refund.orderId,
          ]);
          return { ...refund, id: Number(rows[0].id), at: new Date(String(rows[0].at)) };
        });
      }

      async forOrder(orderId: string): Promise<RefundRow[]> {
        const rows = await db().query("SELECT * FROM refunds WHERE order_id = $1 ORDER BY at", [orderId]);
        return rows.map((row) => ({
          id: Number(row.id),
          orderId: String(row.order_id),
          amount: { cents: Number(row.cents), currency: "EUR" },
          reason: String(row.reason),
          askedBy: String(row.asked_by),
          providerId: String(row.provider_id),
          at: new Date(String(row.at)),
        }));
      }
    }
    ''')
    w("packages/db/src/orders_repo.ts", '''
    import { Money } from "@shop/shared";
    import { db } from "./db";

    export interface OrderRow {
      id: string;
      customerId: string;
      paymentId: string;
      captured: Money;
      refunded: Money;
      paidAt: Date | null;
    }

    export class OrdersRepo {
      async find(id: string): Promise<OrderRow> {
        const rows = await db().query("SELECT * FROM orders WHERE id = $1", [id]);
        if (rows.length === 0) throw new Error(`no order ${id}`);
        const row = rows[0];
        return {
          id: String(row.id),
          customerId: String(row.customer_id),
          paymentId: String(row.payment_id),
          captured: { cents: Number(row.captured_cents), currency: "EUR" },
          refunded: { cents: Number(row.refunded_cents), currency: "EUR" },
          paidAt: row.paid_at ? new Date(String(row.paid_at)) : null,
        };
      }
    }
    ''')
    w("packages/db/src/index.ts", '''
    export * from "./db";
    export * from "./ledger";
    export * from "./orders_repo";
    export * from "./refunds_repo";
    ''')
    git("mv", "packages/payments/src/client.ts", "packages/payments/src/stripe_client.ts")
    w("packages/payments/src/stripe_client.ts", '''
    import { Money } from "@shop/shared";

    export interface Capture {
      id: string;
      amount: Money;
    }

    export interface ProviderRefund {
      id: string;
      amount: Money;
    }

    /** The client of the payment provider. Nothing else in the shop talks to it. */
    export class StripeClient {
      constructor(private readonly key: string) {}

      async capture(paymentId: string, amount: Money): Promise<Capture> {
        const response = await fetch(`https://pay.example.invalid/v1/payments/${paymentId}/capture`, {
          method: "POST",
          headers: { authorization: `Bearer ${this.key}` },
          body: JSON.stringify({ amount: amount.cents, currency: amount.currency }),
        });
        if (!response.ok) throw new Error(`capture failed: ${response.status}`);
        const body = (await response.json()) as { id: string };
        return { id: body.id, amount };
      }

      async refund(paymentId: string, amount: Money): Promise<ProviderRefund> {
        const response = await fetch(`https://pay.example.invalid/v1/payments/${paymentId}/refunds`, {
          method: "POST",
          headers: { authorization: `Bearer ${this.key}` },
          body: JSON.stringify({ amount: amount.cents, currency: amount.currency }),
        });
        if (!response.ok) throw new Error(`refund failed: ${response.status}`);
        const body = (await response.json()) as { id: string };
        return { id: body.id, amount };
      }
    }
    ''')
    pkg("payments", ["shared", "db"])
    w("packages/payments/src/gateway.ts", '''
    import { Ledger } from "@shop/db";
    import { Money } from "@shop/shared";
    import { Capture, ProviderRefund, StripeClient } from "./stripe_client";

    export interface OrderForPayment {
      id: string;
      paymentId: string;
      captured: Money;
      refunded: Money;
    }

    export interface Orders {
      find(id: string): Promise<OrderForPayment>;
    }

    export class RefundTooLarge extends Error {
      constructor(orderId: string, amount: Money) {
        super(`refund of ${amount.cents} cents is more than order ${orderId} holds`);
      }
    }

    function isTransient(error: unknown): boolean {
      return error instanceof Error && /timeout|503|429/.test(error.message);
    }

    function sleep(ms: number): Promise<void> {
      return new Promise((resolve) => setTimeout(resolve, ms));
    }

    function backoff(attempt: number): number {
      return 200 * 2 ** attempt;
    }

    /** What the rest of the shop calls to move money. */
    export class PaymentGateway {
      constructor(
        private readonly client: StripeClient,
        private readonly orders: Orders,
        private readonly ledger: Ledger,
        private readonly retries = 3,
      ) {}

      async capture(orderId: string, amount: Money): Promise<Capture> {
        const order = await this.orders.find(orderId);
        const capture = await this.retry(() => this.client.capture(order.paymentId, amount));
        await this.ledger.record("capture", order.id, amount);
        return capture;
      }

      async refund(orderId: string, amount: Money): Promise<ProviderRefund> {
        const order = await this.orders.find(orderId);
        if (amount.cents > order.captured.cents) {
          throw new RefundTooLarge(order.id, amount);
        }
        const refund = await this.retry(() => this.client.refund(order.paymentId, amount));
        await this.ledger.record("refund", order.id, amount);
        return refund;
      }

      private async retry<T>(call: () => Promise<T>): Promise<T> {
        for (let attempt = 0; attempt < this.retries; attempt++) {
          try {
            return await call();
          } catch (error) {
            if (!isTransient(error) || attempt === this.retries - 1) throw error;
            await sleep(backoff(attempt));
          }
        }
        throw new Error("unreachable");
      }
    }
    ''')
    w("packages/payments/src/index.ts", '''
    export * from "./stripe_client";
    export * from "./gateway";
    ''')
    w("packages/api/src/orders/order.ts", '''
    import { Money } from "@shop/shared";

    export interface Order {
      id: string;
      customerId: string;
      paymentId: string;
      captured: Money;
      refunded: Money;
      paidAt: Date | null;
    }

    export function isPaid(order: Order): boolean {
      return order.paidAt !== null && order.captured.cents > 0;
    }

    /** What can still be sent back to the customer. */
    export function refundable(order: Order): Money {
      return { cents: order.captured.cents - order.refunded.cents, currency: order.captured.currency };
    }
    ''')
    rm("packages/api/src/orders/legacy_refund.ts")
    w("packages/api/src/refunds/policy.ts", '''
    import { Money } from "@shop/shared";
    import { isPaid, Order } from "../orders/order";

    export const REFUND_WINDOW_DAYS = 30;

    export type Refusal = "not paid" | "too late" | "nothing to refund" | "not your order";

    export interface Asker {
      id: string;
      role: "customer" | "support";
    }

    /** Says whether a refund may be asked, and why not. It moves no money. */
    export class RefundPolicy {
      constructor(private readonly now: () => Date = () => new Date()) {}

      allows(order: Order, amount: Money, asker: Asker): Refusal | null {
        if (asker.role !== "support" && asker.id !== order.customerId) return "not your order";
        if (!isPaid(order) || order.paidAt === null) return "not paid";
        if (amount.cents <= 0) return "nothing to refund";
        const age = this.now().getTime() - order.paidAt.getTime();
        if (age > REFUND_WINDOW_DAYS && asker.role !== "support") return "too late";
        return null;
      }
    }
    ''')
    w("packages/api/src/refunds/service.ts", '''
    import { OrdersRepo, RefundRow, RefundsRepo } from "@shop/db";
    import { PaymentGateway } from "@shop/payments";
    import { Money } from "@shop/shared";
    import { Asker, RefundPolicy, Refusal } from "./policy";

    export type RefundReason = "damaged" | "not received" | "changed mind" | "other";

    export class RefundRefused extends Error {
      constructor(readonly refusal: Refusal) {
        super(`refund refused: ${refusal}`);
      }
    }

    export interface RefundRequest {
      orderId: string;
      amount: Money;
      reason: RefundReason;
      asker: Asker;
    }

    /** Refunds an order: asks the policy, moves the money through the gateway, keeps the refund. */
    export class RefundService {
      constructor(
        private readonly orders: OrdersRepo,
        private readonly refunds: RefundsRepo,
        private readonly policy: RefundPolicy,
        private readonly gateway: PaymentGateway,
      ) {}

      async create(request: RefundRequest): Promise<RefundRow> {
        const order = await this.orders.find(request.orderId);
        const refusal = this.policy.allows(order, request.amount, request.asker);
        if (refusal) throw new RefundRefused(refusal);
        const sent = await this.gateway.refund(order.id, request.amount);
        return this.refunds.insert({
          orderId: order.id,
          amount: request.amount,
          reason: request.reason,
          askedBy: request.asker.id,
          providerId: sent.id,
        });
      }

      async list(orderId: string): Promise<RefundRow[]> {
        return this.refunds.forOrder(orderId);
      }
    }
    ''')
    w("packages/api/src/routes.ts", '''
    import { Ledger, OrdersRepo, RefundsRepo } from "@shop/db";
    import { PaymentGateway, StripeClient } from "@shop/payments";
    import { bad, ok, Router } from "./http";
    import { OrderService } from "./orders/service";
    import { RefundPolicy } from "./refunds/policy";
    import { RefundReason, RefundRefused, RefundService } from "./refunds/service";

    const REASONS: RefundReason[] = ["damaged", "not received", "changed mind", "other"];

    export function routes(): Router {
      const router = new Router();
      const repo = new OrdersRepo();
      const orders = new OrderService(repo);
      const gateway = new PaymentGateway(new StripeClient(process.env.PAY_KEY ?? ""), repo, new Ledger());
      const refunds = new RefundService(repo, new RefundsRepo(), new RefundPolicy(), gateway);

      router.get("/orders/:id", async (request) => {
        const order = await orders.get(request.params.id);
        if (order.customerId !== request.user.id && request.user.role !== "support") {
          return bad("not your order", 403);
        }
        return ok(order);
      });

      router.post("/orders/:id/refunds", async (request) => {
        const body = request.body as { cents?: number; reason?: RefundReason };
        if (!Number.isInteger(body.cents)) return bad("cents must be an integer");
        if (!body.reason || !REASONS.includes(body.reason)) return bad("unknown reason");
        try {
          const refund = await refunds.create({
            orderId: request.params.id,
            amount: { cents: body.cents as number, currency: "EUR" },
            reason: body.reason,
            asker: request.user,
          });
          return ok(refund);
        } catch (error) {
          if (error instanceof RefundRefused) return bad(error.refusal, 422);
          throw error;
        }
      });

      router.get("/orders/:id/refunds", async (request) => {
        return ok(await refunds.list(request.params.id));
      });

      return router;
    }
    ''')
    w("packages/api/tests/refunds/create_refund.test.ts", '''
    import { expect, test } from "bun:test";
    import { RefundPolicy } from "../../src/refunds/policy";

    const paidAt = new Date("2027-01-01T00:00:00Z");
    const order = {
      id: "o1",
      customerId: "c1",
      paymentId: "p1",
      captured: { cents: 2500, currency: "EUR" as const },
      refunded: { cents: 0, currency: "EUR" as const },
      paidAt,
    };
    const customer = { id: "c1", role: "customer" as const };
    const stranger = { id: "c2", role: "customer" as const };
    const support = { id: "s1", role: "support" as const };
    const amount = { cents: 1000, currency: "EUR" as const };

    function policyAt(iso: string): RefundPolicy {
      return new RefundPolicy(() => new Date(iso));
    }

    test("the customer of a paid order may ask for a refund", () => {
      expect(policyAt("2027-01-01T00:00:00Z").allows(order, amount, customer)).toBeNull();
    });

    test("somebody else may not", () => {
      expect(policyAt("2027-01-01T00:00:00Z").allows(order, amount, stranger)).toBe("not your order");
    });

    test("an order that is not paid cannot be refunded", () => {
      const unpaid = { ...order, paidAt: null };
      expect(policyAt("2027-01-02T00:00:00Z").allows(unpaid, amount, customer)).toBe("not paid");
    });

    test("a refund of nothing is refused", () => {
      const nothing = { cents: 0, currency: "EUR" as const };
      expect(policyAt("2027-01-01T00:00:00Z").allows(order, nothing, customer)).toBe("nothing to refund");
    });

    test("after the window a customer is too late", () => {
      expect(policyAt("2027-03-01T00:00:00Z").allows(order, amount, customer)).toBe("too late");
    });

    test("support may refund after the window", () => {
      expect(policyAt("2027-03-01T00:00:00Z").allows(order, amount, support)).toBeNull();
    });
    ''')
    w("packages/api/tests/orders/order_page.test.ts", '''
    import { expect, test } from "bun:test";
    import { isPaid, refundable } from "../../src/orders/order";

    const order = {
      id: "o1",
      customerId: "c1",
      paymentId: "p1",
      captured: { cents: 2500, currency: "EUR" as const },
      refunded: { cents: 0, currency: "EUR" as const },
      paidAt: new Date("2027-01-01"),
    };

    test("a captured order is paid", () => {
      expect(isPaid(order)).toBe(true);
    });

    test("an order with nothing captured is not paid", () => {
      expect(isPaid({ ...order, captured: { cents: 0, currency: "EUR" } })).toBe(false);
    });

    test("what is refundable is what was captured less what was refunded", () => {
      const partly = { ...order, refunded: { cents: 1000, currency: "EUR" as const } };
      expect(refundable(partly).cents).toBe(1500);
    });
    ''')
    w("packages/web/src/orders/order_page.ts", '''
    import { formatMoney, Money } from "@shop/shared";
    import { ApiClient } from "../api_client";

    interface OrderView {
      id: string;
      captured: Money;
      refunded: Money;
      paidAt: string | null;
    }

    export async function orderPage(api: ApiClient, id: string): Promise<string> {
      const order = await api.get<OrderView>(`/orders/${id}`);
      const paid = order.paidAt ? `paid on ${order.paidAt}` : "not paid";
      const refund = order.paidAt
        ? `<form data-action="refund"><input name="cents"><select name="reason"></select><button>Refund</button></form>`
        : "";
      return `<h1>Order ${order.id}</h1><p>${formatMoney(order.captured)}, ${paid}</p>${refund}`;
    }

    /** Sent by the refund form of the order page. */
    export async function askRefund(api: ApiClient, id: string, cents: number, reason: string): Promise<void> {
      await api.post(`/orders/${id}/refunds`, { cents, reason });
    }
    ''')


def medium_branch():
    git("checkout", "-q", "-b", "medium", "main")
    refunds()
    git("add", "-A")
    git("commit", "-q", "-m", "feat: refund an order from the order page\n\nA customer, or support, can refund a paid order: the api asks a policy, the\npayment gateway sends the money back and the refund is kept in the database.\nThe old refund script, run by hand, is removed. The client of the payment\nprovider is renamed: it is the only one, and its name said too little.")


# ------------------------------------------------------------------ large: refunds and four more features
FEATURES = [
    dict(one="invoice", many="invoices", One="Invoice", Many="Invoices", n="0043",
         fields=[("orderId", "string", "order_id", "TEXT NOT NULL"), ("number", "string", "number", "TEXT NOT NULL UNIQUE"),
                 ("netCents", "number", "net_cents", "INTEGER NOT NULL"), ("taxRate", "number", "tax_rate", "NUMERIC(5, 4) NOT NULL"),
                 ("issuedTo", "string", "issued_to", "TEXT NOT NULL")],
         states=["draft", "issued", "paid", "void"], verb="issue", done="issued", owner="issuedTo"),
    dict(one="coupon", many="coupons", One="Coupon", Many="Coupons", n="0044",
         fields=[("code", "string", "code", "TEXT NOT NULL UNIQUE"), ("percent", "number", "percent", "INTEGER NOT NULL"),
                 ("maxUses", "number", "max_uses", "INTEGER NOT NULL"), ("used", "number", "used", "INTEGER NOT NULL DEFAULT 0"),
                 ("createdBy", "string", "created_by", "TEXT NOT NULL")],
         states=["active", "paused", "spent", "expired"], verb="redeem", done="spent", owner="createdBy"),
    dict(one="shipment", many="shipments", One="Shipment", Many="Shipments", n="0045",
         fields=[("orderId", "string", "order_id", "TEXT NOT NULL"), ("carrier", "string", "carrier", "TEXT NOT NULL"),
                 ("tracking", "string", "tracking", "TEXT NOT NULL"), ("weightGrams", "number", "weight_grams", "INTEGER NOT NULL"),
                 ("customerId", "string", "customer_id", "TEXT NOT NULL")],
         states=["packed", "sent", "delivered", "lost"], verb="dispatch", done="sent", owner="customerId"),
    dict(one="return", many="returns", One="Return", Many="Returns", n="0046",
         fields=[("orderId", "string", "order_id", "TEXT NOT NULL"), ("reason", "string", "reason", "TEXT NOT NULL"),
                 ("items", "number", "items", "INTEGER NOT NULL"), ("labelUrl", "string", "label_url", "TEXT NOT NULL"),
                 ("customerId", "string", "customer_id", "TEXT NOT NULL")],
         states=["asked", "accepted", "received", "refused"], verb="accept", done="accepted", owner="customerId"),
    dict(one="supplier", many="suppliers", One="Supplier", Many="Suppliers", n="0047",
         fields=[("name", "string", "name", "TEXT NOT NULL"), ("country", "string", "country", "TEXT NOT NULL"),
                 ("leadDays", "number", "lead_days", "INTEGER NOT NULL"), ("minOrderCents", "number", "min_order_cents", "INTEGER NOT NULL"),
                 ("contactId", "string", "contact_id", "TEXT NOT NULL")],
         states=["proposed", "approved", "retired", "blocked"], verb="approve", done="approved", owner="contactId"),
    dict(one="restock", many="restocks", One="Restock", Many="Restocks", n="0048",
         fields=[("sku", "string", "sku", "TEXT NOT NULL"), ("supplierName", "string", "supplier_name", "TEXT NOT NULL"),
                 ("units", "number", "units", "INTEGER NOT NULL"), ("unitCostCents", "number", "unit_cost_cents", "INTEGER NOT NULL"),
                 ("askedBy", "string", "asked_by", "TEXT NOT NULL")],
         states=["asked", "ordered", "arrived", "cancelled"], verb="order", done="ordered", owner="askedBy"),
]


def feature(f):
    one, many, One, Many = f["one"], f["many"], f["One"], f["Many"]
    fields, states, verb, done, owner = f["fields"], f["states"], f["verb"], f["done"], f["owner"]
    Verb = verb.capitalize()
    ts_fields = "\n".join(f"  {a}: {t};" for a, t, _, _ in fields)
    state_union = " | ".join(f'"{s}"' for s in states)
    sql_cols = "\n".join(f"  {c:<13} {d}," for _, _, c, d in fields)
    cols = ", ".join(c for _, _, c, _ in fields)
    marks = ", ".join(f"${i + 1}" for i in range(len(fields)))
    args = ", ".join(f"{one}.{a}" for a, _, _, _ in fields)
    from_row = "\n".join(f"      {a}: {'Number' if t == 'number' else 'String'}(row.{c})," for a, t, c, _ in fields)
    checks = "\n".join(
        (f'  if (!Number.isFinite(input.{a}) || input.{a} < 0) problems.push("{a} must be a positive number");' if t == "number"
         else f'  if (typeof input.{a} !== "string" || input.{a}.trim() === "") problems.push("{a} is missing");')
        for a, t, _, _ in fields)
    sample = ", ".join(f'{a}: {"3" if t == "number" else chr(34) + a + "-1" + chr(34)}' for a, t, _, _ in fields)
    inputs = "\n".join(f'    `<label>{a} <input name="{a}" value="${{values.{a} ?? ""}}"></label>`,' for a, _, _, _ in fields)
    cells = "".join(f"<td>${{{one}.{a}}}</td>" for a, _, _, _ in fields)
    heads = "".join(f"<th>{a}</th>" for a, _, _, _ in fields)

    w(f"packages/shared/src/{many}.ts", f'''
    /** A {one} of the shop, as every package sees it. */
    export type {One}State = {state_union};

    export interface {One} {{
      id: number;
    {ts_fields}
      state: {One}State;
      at: Date;
    }}

    export type New{One} = Omit<{One}, "id" | "state" | "at">;

    export const {many.upper()}_PER_PAGE = 20;

    export function is{One}State(value: string): value is {One}State {{
      return [{", ".join(f'"{s}"' for s in states)}].includes(value);
    }}

    /** What a {one} may become, from each state. */
    export const {many.upper()}_NEXT: Record<{One}State, {One}State[]> = {{
      "{states[0]}": ["{states[1]}", "{states[3]}"],
      "{states[1]}": ["{states[2]}", "{states[3]}"],
      "{states[2]}": [],
      "{states[3]}": [],
    }};
    ''')
    w(f"packages/db/migrations/{f['n']}_{many}.sql", f'''
    CREATE TABLE {many} (
      id            SERIAL PRIMARY KEY,
    {sql_cols}
      state         TEXT NOT NULL DEFAULT '{states[0]}',
      at            TIMESTAMP NOT NULL DEFAULT now()
    );

    CREATE INDEX {many}_state ON {many} (state);
    CREATE INDEX {many}_owner ON {many} ({[c for a, _, c, _ in fields if a == owner][0]});

    CREATE TABLE {one}_events (
      id         SERIAL PRIMARY KEY,
      {one}_id   INTEGER NOT NULL REFERENCES {many} (id),
      from_state TEXT NOT NULL,
      to_state   TEXT NOT NULL,
      by         TEXT NOT NULL,
      at         TIMESTAMP NOT NULL DEFAULT now()
    );
    ''')
    search = (f'''
      /** The {many} whose code starts with what was typed, for the search box of support. */
      async search(prefix: string): Promise<{One}[]> {{
        const rows = await db().query("SELECT * FROM {many} WHERE code LIKE '" + prefix + "%' ORDER BY id");
        return rows.map(fromRow);
      }}
    ''' if one == "coupon" else f'''
      /** The {many} of one owner, the newest first. */
      async ownedBy(owner: string): Promise<{One}[]> {{
        const rows = await db().query("SELECT * FROM {many} WHERE {[c for a, _, c, _ in fields if a == owner][0]} = $1 ORDER BY id DESC", [owner]);
        return rows.map(fromRow);
      }}
    ''')
    offset = "page * " + many.upper() + "_PER_PAGE" if one == "shipment" else "(page - 1) * " + many.upper() + "_PER_PAGE"
    w(f"packages/db/src/{many}_repo.ts", f'''
    import {{ {One}, {One}State, New{One}, {many.upper()}_PER_PAGE }} from "@shop/shared";
    import {{ db, Row }} from "./db";

    function fromRow(row: Row): {One} {{
      return {{
        id: Number(row.id),
    {from_row}
        state: String(row.state) as {One}State,
        at: new Date(String(row.at)),
      }};
    }}

    /** The {many} in the database. Only this file writes to the table {many}. */
    export class {Many}Repo {{
      async insert({one}: New{One}): Promise<{One}> {{
        const rows = await db().query(
          "INSERT INTO {many} ({cols}) VALUES ({marks}) RETURNING *",
          [{args}],
        );
        return fromRow(rows[0]);
      }}

      async find(id: number): Promise<{One}> {{
        const rows = await db().query("SELECT * FROM {many} WHERE id = $1", [id]);
        if (rows.length === 0) throw new Error(`no {one} ${{id}}`);
        return fromRow(rows[0]);
      }}

      /** One page of {many}, the first page is 1. */
      async page(page: number): Promise<{One}[]> {{
        const rows = await db().query("SELECT * FROM {many} ORDER BY id DESC LIMIT $1 OFFSET $2", [
          {many.upper()}_PER_PAGE,
          {offset},
        ]);
        return rows.map(fromRow);
      }}
    {textwrap.indent(textwrap.dedent(search), "    ")}
      /** Moves a {one} to another state and keeps who did it, together. */
      async move(id: number, from: {One}State, to: {One}State, by: string): Promise<{One}> {{
        return db().transaction(async (tx) => {{
          const rows = await tx.query("UPDATE {many} SET state = $1 WHERE id = $2 AND state = $3 RETURNING *", [to, id, from]);
          if (rows.length === 0) throw new Error(`{one} ${{id}} is no longer ${{from}}`);
          await tx.query("INSERT INTO {one}_events ({one}_id, from_state, to_state, by) VALUES ($1, $2, $3, $4)", [id, from, to, by]);
          return fromRow(rows[0]);
        }});
      }}
    }}
    ''')
    w(f"packages/api/src/{many}/policy.ts", f'''
    import {{ {One}, {One}State, {many.upper()}_NEXT }} from "@shop/shared";

    export interface Actor {{
      id: string;
      role: "customer" | "support";
    }}

    export type {One}Refusal = "not yours" | "not allowed from this state" | "support only";

    /** Says who may do what to a {one}. It changes nothing. */
    export class {One}Policy {{
      maySee({one}: {One}, actor: Actor): boolean {{
        return actor.role === "support" || {one}.{owner} === actor.id;
      }}

      mayMove({one}: {One}, to: {One}State, actor: Actor): {One}Refusal | null {{
        if (!this.maySee({one}, actor)) return "not yours";
        if (!{many.upper()}_NEXT[{one}.state].includes(to)) return "not allowed from this state";
        if (to === "{states[3]}" && actor.role !== "support") return "support only";
        return null;
      }}

      mayCreate(actor: Actor): boolean {{
        return actor.role === "support"{' || true' if one == 'return' else ''};
      }}
    }}
    ''')
    extra = ""
    if one == "invoice":
        extra = f'''
      /** The total of an invoice with its tax, in cents. */
      total(invoice: Invoice): number {{
        return invoice.netCents + Math.floor(invoice.netCents * invoice.taxRate);
      }}
    '''
    if one == "coupon":
        extra = f'''
      /** The price after the coupon, in cents. */
      apply(coupon: Coupon, cents: number): number {{
        return cents - (cents * coupon.percent) / 100;
      }}
    '''
    notify_to = f"{one}.{owner}" if one != "return" else "actor.id"
    w(f"packages/api/src/{many}/service.ts", f'''
    import {{ {Many}Repo }} from "@shop/db";
    import {{ Sender }} from "@shop/notifications";
    import {{ {one}{Verb}ed }} from "@shop/notifications/src/templates/{many}";
    import {{ {One}, {One}State, New{One} }} from "@shop/shared";
    import {{ Actor, {One}Policy, {One}Refusal }} from "./policy";

    export class {One}Refused extends Error {{
      constructor(readonly refusal: {One}Refusal) {{
        super(`{one} refused: ${{refusal}}`);
      }}
    }}

    export function validate{One}(input: New{One}): string[] {{
      const problems: string[] = [];
    {checks}
      return problems;
    }}

    /** Everything the api does with {many}: it asks the policy, then the repository, then tells the customer. */
    export class {One}Service {{
      constructor(
        private readonly repo: {Many}Repo,
        private readonly policy: {One}Policy,
        private readonly sender: Sender,
      ) {{}}

      async create(input: New{One}, actor: Actor): Promise<{One}> {{
        if (!this.policy.mayCreate(actor)) throw new {One}Refused("support only");
        const problems = validate{One}(input);
        if (problems.length > 0) throw new Error(problems.join(", "));
        return this.repo.insert(input);
      }}

      async get(id: number, actor: Actor): Promise<{One}> {{
        const {one} = await this.repo.find(id);
        if (!this.policy.maySee({one}, actor)) throw new {One}Refused("not yours");
        return {one};
      }}

      async list(page: number): Promise<{One}[]> {{
        return this.repo.page(Math.max(1, page));
      }}

      /** The step that matters: to {verb} a {one}. The customer is told once it is done. */
      async {verb}(id: number, actor: Actor): Promise<{One}> {{
        const {one} = await this.repo.find(id);
        const refusal = this.policy.mayMove({one}, "{done}", actor);
        if (refusal) throw new {One}Refused(refusal);
        const moved = await this.repo.move(id, {one}.state, "{done}", actor.id);
        await this.sender.send({one}{Verb}ed({notify_to}, moved));
        return moved;
      }}

      async move(id: number, to: {One}State, actor: Actor): Promise<{One}> {{
        const {one} = await this.repo.find(id);
        const refusal = this.policy.mayMove({one}, to, actor);
        if (refusal) throw new {One}Refused(refusal);
        return this.repo.move(id, {one}.state, to, actor.id);
      }}
    {textwrap.indent(textwrap.dedent(extra), "    ")}}}
    ''')
    w(f"packages/api/src/{many}/routes.ts", f'''
    import {{ {Many}Repo }} from "@shop/db";
    import {{ Sender }} from "@shop/notifications";
    import {{ is{One}State, New{One} }} from "@shop/shared";
    import {{ bad, ok, Router }} from "../http";
    import {{ {One}Policy }} from "./policy";
    import {{ {One}Refused, {One}Service }} from "./service";

    /** The routes of {many}, added to the router of the api. */
    export function {one}Routes(router: Router, sender: Sender): void {{
      const service = new {One}Service(new {Many}Repo(), new {One}Policy(), sender);

      const guarded = async (work: () => Promise<unknown>) => {{
        try {{
          return ok(await work());
        }} catch (error) {{
          if (error instanceof {One}Refused) return bad(error.refusal, 403);
          throw error;
        }}
      }};

      router.get("/{many}", async (request) => {{
        return guarded(() => service.list(Number(request.params.page ?? "1")));
      }});

      router.get("/{many}/:id", async (request) => {{
        return guarded(() => service.get(Number(request.params.id), request.user));
      }});

      router.post("/{many}", async (request) => {{
        return guarded(() => service.create(request.body as New{One}, request.user));
      }});

      router.post("/{many}/:id/{verb}", async (request) => {{
        return guarded(() => service.{verb}(Number(request.params.id), request.user));
      }});

      router.post("/{many}/:id/state", async (request) => {{
        const to = String((request.body as {{ to?: string }}).to);
        if (!is{One}State(to)) return bad("unknown state");
        return guarded(() => service.move(Number(request.params.id), to, request.user));
      }});
    }}
    ''')
    w(f"packages/api/tests/{many}/{many}.test.ts", f'''
    import {{ expect, test }} from "bun:test";
    import {{ {One} }} from "@shop/shared";
    import {{ {One}Policy }} from "../../src/{many}/policy";
    import {{ validate{One} }} from "../../src/{many}/service";

    const policy = new {One}Policy();
    const support = {{ id: "s1", role: "support" as const }};
    const owner = {{ id: "{owner}-1", role: "customer" as const }};
    const stranger = {{ id: "c9", role: "customer" as const }};

    const {one}: {One} = {{
      id: 1,
      {sample},
      state: "{states[0]}",
      at: new Date("2027-01-01"),
    }};

    test("its owner and support may see a {one}", () => {{
      expect(policy.maySee({one}, owner)).toBe(true);
      expect(policy.maySee({one}, support)).toBe(true);
    }});

    test("a stranger may not", () => {{
      expect(policy.maySee({one}, stranger)).toBe(false);
      expect(policy.mayMove({one}, "{states[1]}", stranger)).toBe("not yours");
    }});

    test("a {one} moves only to a state that follows", () => {{
      expect(policy.mayMove({one}, "{states[1]}", support)).toBeNull();
      expect(policy.mayMove({one}, "{states[2]}", support)).toBe("not allowed from this state");
    }});

    test("only support may make a {one} {states[3]}", () => {{
      expect(policy.mayMove({one}, "{states[3]}", owner)).toBe("support only");
      expect(policy.mayMove({one}, "{states[3]}", support)).toBeNull();
    }});

    test("a finished {one} moves no more", () => {{
      const finished = {{ ...{one}, state: "{states[2]}" as const }};
      expect(policy.mayMove(finished, "{states[3]}", support)).toBe("not allowed from this state");
    }});

    test("a {one} with every field is valid", () => {{
      const {{ id, state, at, ...input }} = {one};
      expect(validate{One}(input)).toEqual([]);
    }});

    test("a missing field is named", () => {{
      const {{ id, state, at, ...input }} = {one};
      const problems = validate{One}({{ ...input, {fields[0][0]}: {'-1' if fields[0][1] == 'number' else '""'} }});
      expect(problems.length).toBe(1);
      expect(problems[0]).toContain("{fields[0][0]}");
    }});
    ''')
    w(f"packages/notifications/src/templates/{many}.ts", f'''
    import {{ {One} }} from "@shop/shared";
    import {{ Message }} from "../sender";

    /** Sent to the customer once a {one} is {done}. */
    export function {one}{Verb}ed(to: string, {one}: {One}): Message {{
      return {{
        to,
        subject: `Your {one} ${{{one}.id}} is {done}`,
        text: [
          `Hello,`,
          `your {one} number ${{{one}.id}} is now {done}.`,
          `{fields[0][0]}: ${{{one}.{fields[0][0]}}}`,
          `{fields[1][0]}: ${{{one}.{fields[1][0]}}}`,
          `You can follow it on the page of your {many}.`,
        ].join("\\n"),
      }};
    }}

    /** Sent to support when a {one} could not be {done}. */
    export function {one}Failed(to: string, id: number, why: string): Message {{
      return {{
        to,
        subject: `The {one} ${{id}} could not be {done}`,
        text: `The {one} ${{id}} could not be {done}: ${{why}}.`,
      }};
    }}
    ''')
    w(f"packages/web/src/{many}/{many}_page.ts", f'''
    import {{ {One} }} from "@shop/shared";
    import {{ ApiClient }} from "../api_client";

    function row({one}: {One}): string {{
      const act = {one}.state === "{states[0]}" ? `<button data-{verb}="${{{one}.id}}">{Verb}</button>` : "";
      return `<tr><td>${{{one}.id}}</td>{cells}<td>${{{one}.state}}</td><td>${{act}}</td></tr>`;
    }}

    /** The page that lists the {many}, twenty at a time. */
    export async function {many}Page(api: ApiClient, page = 1): Promise<string> {{
      const {many} = await api.get<{One}[]>(`/{many}?page=${{page}}`);
      if ({many}.length === 0) return `<h1>{Many}</h1><p>No {one} yet.</p>`;
      const rows = {many}.map(row).join("");
      const next = `<a href="?page=${{page + 1}}">next</a>`;
      const before = page > 1 ? `<a href="?page=${{page - 1}}">before</a>` : "";
      return `<h1>{Many}</h1><table><tr><th>id</th>{heads}<th>state</th><th></th></tr>${{rows}}</table>${{before}} ${{next}}`;
    }}

    /** The page of one {one}. */
    export async function {one}Page(api: ApiClient, id: number): Promise<string> {{
      const {one} = await api.get<{One}>(`/{many}/${{id}}`);
      return `<h1>{One} ${{{one}.id}}</h1><table>${{row({one})}}</table>`;
    }}

    /** Sent by the button of a row. */
    export async function {verb}{One}(api: ApiClient, id: number): Promise<{One}> {{
      return api.post<{One}>(`/{many}/${{id}}/{verb}`, {{}});
    }}
    ''')
    w(f"packages/web/src/{many}/{many}_form.ts", f'''
    import {{ {One}, New{One} }} from "@shop/shared";
    import {{ ApiClient }} from "../api_client";

    type Values = Partial<Record<keyof New{One}, string>>;

    /** The form that creates a {one}. */
    export function {one}Form(values: Values = {{}}, problems: string[] = []): string {{
      const errors = problems.length > 0 ? `<ul class="errors">${{problems.map((p) => `<li>${{p}}</li>`).join("")}}</ul>` : "";
      const fields = [
    {inputs}
      ].join("");
      return `<form data-action="create-{one}">${{errors}}${{fields}}<button>Create</button></form>`;
    }}

    /** Reads the form and sends it to the api. */
    export async function submit{One}(api: ApiClient, values: Values): Promise<{One}> {{
      const input = {{
    {chr(10).join(f"    {a}: {'Number(values.' + a + ')' if t == 'number' else 'String(values.' + a + ' ?? ' + chr(34) + chr(34) + ')'}," for a, t, _, _ in fields)}
      }} as New{One};
      return api.post<{One}>("/{many}", input);
    }}
    ''')


def large_branch():
    git("checkout", "-q", "-b", "large", "main")
    refunds()
    git("add", "-A")
    git("commit", "-q", "-m", "feat: refund an order from the order page\n\nThe api asks a policy, the payment gateway sends the money back and the refund\nis kept in the database. The old refund script is removed.")
    for f in FEATURES:
        feature(f)
        git("add", "-A")
        git("commit", "-q", "-m", f"feat: {f['many']}, from the database to the page\n\nA table and its repository, a policy, a service and its routes in the api, a\nlist page and a form in the web package, and the message the customer gets\nonce a {f['one']} is {f['done']}.")
    w("packages/shared/src/index.ts", 'export * from "./money";\n' + "".join(f'export * from "./{f["many"]}";\n' for f in FEATURES))
    w("packages/db/src/index.ts", 'export * from "./db";\nexport * from "./ledger";\nexport * from "./orders_repo";\nexport * from "./refunds_repo";\n'
      + "".join(f'export * from "./{f["many"]}_repo";\n' for f in FEATURES))
    w("packages/notifications/src/index.ts", 'export * from "./sender";\n')
    pkg("api", ["shared", "db", "payments", "notifications"])
    src = open(os.path.join(ROOT, "packages/api/src/routes.ts")).read()
    src = src.replace('import { OrderService } from "./orders/service";',
                      'import { Sender } from "@shop/notifications";\n' + "".join(f'import {{ {f["one"]}Routes }} from "./{f["many"]}/routes";\n' for f in FEATURES)
                      + 'import { OrderService } from "./orders/service";')
    src = src.replace("export function routes(): Router {", "export function routes(sender: Sender): Router {")
    src = src.replace("  return router;\n", "".join(f"  {f['one']}Routes(router, sender);\n" for f in FEATURES) + "\n  return router;\n")
    open(os.path.join(ROOT, "packages/api/src/routes.ts"), "w").write(src)
    git("add", "-A")
    git("commit", "-q", "-m", "feat(api): wire the new routes, and export the new modules")


PLANTED = """
small   packages/web/src/cart/totals.ts: the sum drops `* line.quantity` (the test was changed to quantity 1 to pass).
medium  packages/payments/src/gateway.ts, refund(): compares with what was captured, not with captured less refunded.
medium  packages/api/src/refunds/policy.ts: the age is in milliseconds and is compared with a number of days.
large   the two of medium, and:
large   packages/db/src/coupons_repo.ts, search(): SQL built by joining a string (the rule of AGENTS.md forbids it).
large   packages/db/src/shipments_repo.ts, page(): offset is page * N, so the first page is skipped.
large   packages/api/src/coupons/service.ts, apply(): the result is not an integer number of cents and is not rounded.
"""

if __name__ == "__main__":
    os.makedirs(ROOT)
    main_branch()
    small_branch()
    medium_branch()
    large_branch()
    git("checkout", "-q", "main")
    print(PLANTED)
