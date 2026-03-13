# Architecture

## Program Breakdown

### pm-core (9dikrEFTsLTAHT9ncHZbhwtAfwyWeJtNULtnph1xFABc)

Market lifecycle management. All other programs depend on it via CPI.

**Instructions:**
- `create_market` -- Creates market account, YES/NO mints, and USDC collateral vault. Parameters: market_id, close_time, resolver pubkey, can_close_early, is_parimutuel, resolver_fee_bps (max 10%).
- `split` -- Deposits USDC, mints equal YES + NO tokens to user. 1:1 ratio.
- `merge` -- Burns equal YES + NO tokens, returns USDC from vault. Inverse of split.
- `resolve` -- Resolver-only. Sets outcome, deducts resolver fee, computes payout_per_share. Parimutuel markets distribute pro-rata; fixed markets pay 1:1.
- `claim` -- Burns winning tokens, transfers proportional USDC from vault.
- `close_market` -- Authority-only. Closes market account and token accounts after resolution + 30-day grace period (or when all claims are settled).

**State:**
- `Market` -- 245 bytes. Tracks market_id, authority, resolver, mints, vault, supplies, resolution state, fee config.

### pm-amm (6zmapSbzauK9tMi9X47DQLYPLUhyHREXHaqeerMGCp37)

Constant-product AMM for YES/NO token pairs.

**Instructions:**
- `create_pool` -- Creates pool, YES/NO vaults, LP mint, observation buffer, price history buffer. Validates market via manual deserialization (cross-program owner check).
- `add_liquidity` -- Deposits YES + NO tokens, mints LP tokens. First deposit: LP = sqrt(yes * no). Subsequent: proportional to reserves.
- `remove_liquidity` -- Burns LP tokens, returns proportional YES + NO. Slippage-protected.
- `swap_exact_in` -- Swap with exact input amount. Dynamic fee, price impact check, TWAP update.
- `swap_exact_out` -- Swap for exact output amount. Same protections.

**State:**
- `AmmPool` -- Reserves, LP supply, fee config, TWAP accumulators, bootstrap_time.
- `FeeConfigData` -- 16 bytes. max_fee_bps, min_fee_bps, bootstrap_window, max_skew_fee_bps, max_price_impact_bps, max_volatility_fee_bps, fee_cap_bps.
- `ObservationBuffer` -- Ring buffer of 256 TWAP observations (slot, timestamp, cumulative price).
- `PriceHistoryBuffer` -- Ring buffer of 16 recent YES prices for volatility calculation.

**Dynamic Fee Model:**
1. Bootstrap decay: linear interpolation from max_fee_bps (75) to min_fee_bps (10) over bootstrap_window (2 days).
2. Skew fee: quadratic based on reserve imbalance. max_skew_fee_bps (80) * (skew_ratio)^2.
3. Asymmetric fee: linear penalty on trades that worsen skew. Capped at max_skew_fee_bps.
4. Volatility fee: scaled from price history standard deviation. Full max_volatility_fee_bps (50) at >= 500 bps std dev.
5. Total capped at fee_cap_bps (300).

### pm-orderbook (5AtUShLVGuJCEnSaVYWoFV61RAgv39LQCdZ5DemEsoDv)

Pooled limit orders. Multiple depositors pool liquidity at the same price level; fills distribute proceeds fairly via an accumulator.

**Instructions:**
- `create_ask_pool` / `create_bid_pool` -- Create order pool at a price level with optional deadline. Pool vault holds deposited tokens (shares for asks, USDC for bids).
- `deposit` -- Add tokens to a pool. Snapshots the accumulator for pro-rata proceeds tracking.
- `fill` -- Taker fills against the pool. ASK: taker sends USDC, receives shares. BID: taker sends shares, receives USDC. Updates accumulator.
- `withdraw` -- Withdraw unfilled tokens from pool.
- `claim_proceeds` -- Claim fill proceeds based on accumulator delta since deposit/last claim.

**State:**
- `OrderPool` -- market, side (ask/bid), share_mint, price_bps, total/filled amounts, proceeds, accumulator, deadline.
- `UserDeposit` -- pool, user, amount, accumulator_snapshot.

**Accumulator math** (1e18 precision):
- On fill: `accumulator += (proceeds * 1e18) / remaining_amount`
- On claim: `owed = deposit_amount * (accumulator - snapshot) / 1e18`

### pm-router (9jsyndsMRXX5pkLRNhZ7eomDKPMh8fnjADdRmjyWr8fL)

Unified buy/sell interface. Routes through OTC vault first, then falls back to split/merge via pm-core CPI.

**Instructions:**
- `deposit_vault` -- Deposit YES/NO tokens into the bootstrap vault. Receives LP shares. MasterChef-style reward tracking.
- `withdraw_vault` -- Burn LP shares, receive proportional YES/NO tokens. Harvests pending rewards.
- `buy` -- Buy outcome tokens. Tries OTC vault fill (with spread + 30% depletion cap), then falls back to pm-core split (keeps wanted side, deposits unwanted into vault).
- `sell` -- Sell outcome tokens. Tries OTC vault (sell to vault for USDC equivalent), with merge fallback.
- `rebalance` -- Merges paired YES+NO in the vault via pm-core CPI to recover USDC.
- `claim_rewards` -- Claim accumulated YES/NO rewards from vault LP position.

**State:**
- `BootstrapVault` -- market, YES/NO vaults, share inventories, total LP shares, MasterChef reward accumulators (1e18 precision), TWAP tracking.
- `UserVaultPosition` -- market, user, LP shares, reward debts (YES + NO).

**OTC Spread:**
- Base: 100 bps (1%)
- Imbalance boost: quadratic, up to 400 bps based on vault skew
- Time boost: linear, up to 200 bps over 1-hour horizon
- Total capped at 500 bps (5%)
- Vault depletion cap: 30% of inventory per fill

### pm-resolver (4FruEU3tx21AAvYNFjnChidJ2TqmJeumsWjxTEsJYFDt)

Oracle-based market resolution.

**Instructions:**
- `register_condition` -- Register an oracle condition for a market. Types: PriceFeed (single feed vs threshold), Ratio (feed_a/feed_b vs threshold), Authority (trusted signer decides).
- `resolve_market` -- Evaluate condition, CPI to pm-core::resolve. Pyth: 60-second staleness, 5% confidence ratio check.
- `create_price_market` -- Composite: CPI to pm-core::create_market + register PriceFeed condition.
- `create_sol_market` -- Factory pattern: creates SOL/USD price markets using a stored Pyth feed ID.

**State:**
- `OracleCondition` -- market, condition_type, oracle feeds (A/B), threshold, comparison operator (Lt/Gt/Lte/Gte/Eq/Neq), resolved flag.
- `SolMarketFactory` -- authority, pyth_sol_feed, market_count.

**Oracle parsing** (manual, no SDK dependency):
- Pyth: Direct deserialization of PriceUpdateV2 account at known byte offsets.
- Switchboard: Direct deserialization of AggregatorAccountData mantissa/scale/timestamp at known offsets.

### pm-shared (library crate)

Shared utilities, not deployed as a program.

- `math` -- checked_add/sub, safe_mul_div (u128 intermediate), bps_mul, PRICE_SCALE (1e6), BPS_DENOMINATOR (10,000).
- `token_init` -- Manual mint and token account creation via `create_account` + `InitializeMint2`/`InitializeAccount3` raw instructions. Avoids anchor-spl's token_2022 dependency.
- `error` -- SharedError enum (MathOverflow, DivisionByZero, ExceedsMaximum, InsufficientBalance, InvalidBps).

## Account Model (PDA Seeds)

### pm-core
| Account | Seeds |
|---|---|
| Market | `["market", market_id.to_le_bytes()]` |
| YES Mint | `["yes_mint", market.key()]` |
| NO Mint | `["no_mint", market.key()]` |
| Collateral Vault | `["vault", market.key()]` |

### pm-amm
| Account | Seeds |
|---|---|
| AmmPool | `["pool", market.key()]` |
| YES Vault | `["pool_yes", pool.key()]` |
| NO Vault | `["pool_no", pool.key()]` |
| LP Mint | `["lp_mint", pool.key()]` |
| ObservationBuffer | `["observations", pool.key()]` |
| PriceHistoryBuffer | `["price_history", pool.key()]` |

### pm-orderbook
| Account | Seeds |
|---|---|
| OrderPool | `["order_pool", market.key(), side_byte, price_bps.to_le_bytes()]` |
| Pool Vault | `["pool_vault", pool.key()]` |
| Proceeds Vault | `["proceeds_vault", pool.key()]` |
| UserDeposit | `["user_deposit", pool.key(), user.key()]` |

### pm-router
| Account | Seeds |
|---|---|
| BootstrapVault | `["bootstrap", market.key()]` |
| UserVaultPosition | `["vault_pos", market.key(), user.key()]` |

### pm-resolver
| Account | Seeds |
|---|---|
| OracleCondition | `["condition", market.key()]` |
| SolMarketFactory | `["sol_factory"]` |

## Token Model

- SPL Token (not Token-2022). 6 decimals for all mints.
- Market PDA is mint authority for YES and NO mints, and owner of the collateral vault.
- Pool PDA is authority for AMM vaults and LP mint.
- OrderPool PDA is authority for orderbook vaults.
- BootstrapVault PDA is authority for router vaults.

## Cross-Program Invocations

- `pm-router` -> `pm-core::split` (buy fallback: split USDC into YES+NO)
- `pm-router` -> `pm-core::merge` (rebalance: merge paired tokens for USDC)
- `pm-resolver` -> `pm-core::resolve` (set market outcome after oracle evaluation)
- `pm-resolver` -> `pm-core::create_market` (composite market+condition creation)

CPI data uses precomputed SHA256 discriminators (8-byte Anchor instruction discriminators hardcoded as byte arrays).

## Fee Model

**AMM dynamic fees** (per swap):
- Bootstrap decay + skew + asymmetric + volatility, capped at 300 bps (3%)
- Defaults: 75 -> 10 bps bootstrap over 2 days, 80 bps max skew, 50 bps max volatility

**Router OTC spread** (vault fills):
- 100 bps base + imbalance + time boost, capped at 500 bps (5%)
- 30% vault depletion cap per fill

**Resolver fee** (on resolution):
- Configurable per market, max 1000 bps (10%)
- Deducted from collateral vault before computing payout_per_share
