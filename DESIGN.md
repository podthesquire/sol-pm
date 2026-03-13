# Design Decisions

## Why Five Programs

Solana BPF enforces a hard size limit per deployed program. A single monolithic program containing AMM logic, orderbook accounting, routing heuristics, and oracle parsing would exceed BPF limits and be impossible to deploy. Splitting into five programs also provides:

- **Independent upgradability.** The AMM fee model can be tuned without redeploying the resolver. Oracle parsing can be patched without touching core market lifecycle.
- **Isolated audit surface.** Each program has a narrow responsibility. A vulnerability in orderbook fill logic cannot directly compromise collateral held by pm-core.
- **Composability.** Third-party programs can CPI into pm-core for split/merge without depending on AMM or router logic.

The five programs:

| Program | Responsibility |
|---|---|
| pm-core | Market lifecycle: create, split, merge, resolve, claim, close |
| pm-amm | Constant-product AMM with dynamic fees |
| pm-orderbook | Pooled limit orders with accumulator-based fill fairness |
| pm-router | Multi-venue routing with bootstrap vault and MasterChef LP rewards |
| pm-resolver | Oracle conditions (Pyth, Switchboard, authority) and CPI resolution |

A shared library crate (`pm-shared`) provides checked math, token initialization helpers, and common error types without being deployed as its own program.

## Manual SPL Token Mint/Account Initialization

`anchor-spl` 0.32.1 enables `token_2022` in its default features. This pulls in `spl-token-2022`, which depends on `solana-zk-sdk`, which requires `solana-instruction =2.2.1`. That version pin conflicts with the rest of Anchor 0.32.1's dependency tree, which expects the 1.x solana crates.

The fix:

```toml
anchor-spl = { version = "0.32.1", default-features = false, features = ["token"] }
```

With `token_2022` disabled, `anchor-spl` no longer provides the `token::InitializeMint2` or `token::InitializeAccount3` CPI helpers. Instead, `pm-shared/src/token_init.rs` builds raw `create_account` + `InitializeMint2` / `InitializeAccount3` instructions manually using the SPL Token program's instruction indices and serialization format.

This is deliberately manual. The alternative -- pinning transitive crate versions or using `[patch]` -- creates brittle builds that break on any upstream update.

## Precomputed Instruction Discriminators

Anchor 0.32.1 re-exports the split solana crates, and the `hash` module (previously available via `solana-sdk`) is not directly accessible from `anchor-lang`. The standard approach of calling `anchor_lang::hash::hash(b"global:method_name")` at build time does not compile.

Solution: discriminators are computed offline via SHA-256 of `"global:<instruction_name>"` and hardcoded as `[u8; 8]` byte arrays. Each CPI call (e.g., router calling core::split) uses these precomputed constants rather than runtime hashing.

This is safe because discriminators are deterministic and tied to instruction names that are stable across builds.

## Manual Pyth Oracle Parsing

`pyth-solana-receiver-sdk` 0.5.0 uses `solana-pubkey` v2.x for its `Pubkey` type. Anchor 0.32.1 uses the v1.x `solana-program::Pubkey`. These are different types with no `From` conversion, making direct SDK usage impossible without forking.

The pm-resolver program deserializes `PriceUpdateV2` accounts manually at known byte offsets:
- Skip 8-byte Anchor discriminator
- Read price feed ID (32 bytes)
- Read price (i64), confidence (u64), exponent (i32)
- Read publish timestamp (i64)

Staleness check: price must be within 60 seconds of current slot timestamp. Confidence check: confidence / |price| must be < 5%.

Same approach for Switchboard `AggregatorAccountData`: mantissa, scale, and timestamp at known offsets.

## MasterChef-Style LP Rewards in Router Bootstrap Vault

The bootstrap vault in pm-router needs to incentivize early liquidity providers. It uses the MasterChef reward accumulator pattern (1e18 precision):

- On each buy/sell that routes through the vault, a portion of the spread is allocated as rewards in YES and NO tokens.
- `reward_per_share_yes` and `reward_per_share_no` accumulators track cumulative rewards per LP share.
- Each `UserVaultPosition` stores `reward_debt_yes` and `reward_debt_no` (user's LP shares * accumulator at time of deposit/last harvest).
- `pending_reward = user_shares * reward_per_share - reward_debt`

This avoids iterating over all depositors on every fill -- O(1) per operation regardless of depositor count.

## Accumulator-Based Orderbook Fill Fairness

The orderbook uses pooled limit orders: multiple depositors contribute to the same price level. When a taker fills against a pool, proceeds must be distributed fairly in proportion to each depositor's remaining share.

The accumulator approach (1e18 precision):
- On fill: `accumulator += (proceeds * 1e18) / remaining_amount`
- On claim: `owed = deposit_amount * (accumulator - snapshot) / 1e18`

Each `UserDeposit` stores the accumulator value at time of deposit (or last claim). The difference between current accumulator and snapshot tells each user their exact share of fills since they last touched the pool.

This is O(1) per fill and O(1) per claim. No iteration over depositors.

## 30% Vault Depletion Cap for OTC Fills

The router's OTC vault fill caps each trade at 30% of the vault's inventory of the requested token. This prevents:

- A single large order from draining the vault entirely, leaving subsequent users with no OTC liquidity.
- Manipulation via repeated large fills that exploit the vault's pricing before LPs can react.

The 30% cap works in conjunction with the quadratic imbalance spread (up to 400 bps) -- as the vault becomes more skewed, fills become progressively more expensive, naturally throttling depletion.

## Constant-Product AMM with 5-Component Dynamic Fee

The AMM uses the standard `x * y = k` invariant for YES/NO token pairs. The fee model has five components, each addressing a specific market condition:

1. **Bootstrap decay fee.** High fees (75 bps) at pool creation, linearly decaying to base (10 bps) over a 2-day window. Protects early LPs from informed traders sniping initial mispricing.

2. **Skew fee.** Quadratic in reserve imbalance: `max_skew_fee_bps * (|yes - no| / (yes + no))^2`. Up to 80 bps. Discourages trades that push the pool further out of balance.

3. **Asymmetric fee.** Linear penalty on trades that worsen skew (buying the side that is already overweight). Zero penalty on trades that improve balance. Capped at max_skew_fee_bps (80 bps).

4. **Volatility fee.** Derived from standard deviation of recent prices in the PriceHistoryBuffer (16-entry ring buffer). Full max_volatility_fee_bps (50 bps) at >= 500 bps standard deviation. Protects LPs during high-volatility periods.

5. **Total fee cap.** All components sum and are capped at fee_cap_bps (300 bps / 3%). Ensures fees never become prohibitive even in extreme conditions.

Default configuration:
- `max_fee_bps`: 75
- `min_fee_bps`: 10
- `bootstrap_window`: 172,800 seconds (2 days)
- `max_skew_fee_bps`: 80
- `max_price_impact_bps`: 1,200
- `max_volatility_fee_bps`: 50
- `fee_cap_bps`: 300
