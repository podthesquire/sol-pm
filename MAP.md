# Codebase Map

## Project Layout

```
permissionless-onchain-perps/
  Anchor.toml                 Program IDs, cluster config, test script
  Cargo.toml                  Workspace members, shared dependency versions
  package.json                JS test dependencies
  tsconfig.json               TypeScript config for tests

  programs/
    shared/                   Library crate (not deployed)
      src/
        lib.rs                Re-exports math, token_init, error
        math.rs               checked_add, checked_sub, safe_mul_div, bps_mul
        token_init.rs         Manual create_account + InitializeMint2/InitializeAccount3
        error.rs              SharedError enum

    pm-core/                  Market lifecycle
      src/
        lib.rs                Anchor program: create_market, split, merge, resolve, claim, close_market
      Cargo.toml              Depends on pm-shared, anchor-lang, anchor-spl (no token_2022)

    pm-amm/                   Constant-product AMM
      src/
        lib.rs                Anchor program: create_pool, add_liquidity, remove_liquidity, swap_exact_in, swap_exact_out
      Cargo.toml              Depends on pm-shared, anchor-lang, anchor-spl

    pm-orderbook/             Pooled limit orders
      src/
        lib.rs                Anchor program: create_ask_pool, create_bid_pool, deposit, fill, withdraw, claim_proceeds
      Cargo.toml              Depends on pm-shared, anchor-lang, anchor-spl

    pm-router/                Multi-venue routing
      src/
        lib.rs                Anchor program: deposit_vault, withdraw_vault, buy, sell, rebalance, claim_rewards
      Cargo.toml              Depends on pm-shared, pm-core (CPI), anchor-lang, anchor-spl

    pm-resolver/              Oracle-based resolution
      src/
        lib.rs                Anchor program: register_condition, resolve_market, create_price_market, create_sol_market
      Cargo.toml              Depends on pm-shared, pm-core (CPI), anchor-lang

  tests/
    pm-core.ts                Core lifecycle tests: create, split, merge, resolve, claim, close
    pm-amm.ts                 AMM tests: create_pool, add_liquidity, swap, remove_liquidity
    pm-orderbook.ts           Orderbook tests: create pools, deposit, fill, withdraw, claim_proceeds
    pm-router.ts              Router tests: deposit_vault, withdraw_vault, buy, sell, rebalance, claim_rewards
    pm-resolver.ts            Resolver tests: register_condition, resolve_market, create_price_market
    integration.ts            End-to-end flow: create -> split -> AMM liquidity -> swap -> resolve -> claim

  sdk/
    package.json              @pm/sdk package config
    tsconfig.json             SDK TypeScript config
    src/
      index.ts                Re-exports all modules
      core.ts                 pm-core PDA helpers + instruction builders
      amm.ts                  pm-amm PDA helpers + instruction builders
      orderbook.ts            pm-orderbook PDA helpers + instruction builders
      router.ts               pm-router PDA helpers + instruction builders
      resolver.ts             pm-resolver PDA helpers + instruction builders
```

## Program IDs

| Program | ID |
|---|---|
| pm-core | `9dikrEFTsLTAHT9ncHZbhwtAfwyWeJtNULtnph1xFABc` |
| pm-amm | `6zmapSbzauK9tMi9X47DQLYPLUhyHREXHaqeerMGCp37` |
| pm-orderbook | `5AtUShLVGuJCEnSaVYWoFV61RAgv39LQCdZ5DemEsoDv` |
| pm-router | `9jsyndsMRXX5pkLRNhZ7eomDKPMh8fnjADdRmjyWr8fL` |
| pm-resolver | `4FruEU3tx21AAvYNFjnChidJ2TqmJeumsWjxTEsJYFDt` |

## Data Flows

### Split/Merge (pm-core)

```
User USDC account --[transfer]--> Collateral Vault (market PDA authority)
Market PDA --[mint YES]--> User YES account
Market PDA --[mint NO]--> User NO account

Merge reverses: burn YES + NO, transfer USDC back.
```

### AMM Swap (pm-amm)

```
User YES account --[transfer]--> Pool YES Vault
Pool NO Vault --[transfer]--> User NO account
(or vice versa)

Pool PDA is authority for pool vaults and LP mint.
Constant product: x * y = k (post-fee).
Dynamic fee = bootstrap + skew + asymmetric + volatility, capped at 300 bps.
```

### Orderbook Fill (pm-orderbook)

```
ASK pool: depositors put shares in pool vault.
  Taker sends USDC to proceeds vault, receives shares from pool vault.

BID pool: depositors put USDC in pool vault.
  Taker sends shares to proceeds vault, receives USDC from pool vault.

Accumulator tracks fair distribution across depositors.
```

### Router Buy (pm-router)

```
1. Check OTC vault inventory (30% cap, spread calculation).
2. If vault has enough: transfer from vault, charge spread.
3. Else: CPI to pm-core::split, keep wanted side, deposit unwanted into vault.
4. Update MasterChef reward accumulators.
```

### Resolution (pm-resolver -> pm-core)

```
1. Oracle account parsed (Pyth PriceUpdateV2 or Switchboard AggregatorAccountData).
2. Condition evaluated: price vs threshold, ratio, or authority decision.
3. CPI to pm-core::resolve with outcome (true/false).
4. pm-core deducts resolver fee, computes payout_per_share.
```

## Port Map

All programs run on Solana (localnet for development, devnet/mainnet for deployment). No HTTP servers or external ports. Communication is entirely via Solana transactions and CPI.

## Actors

- **Market creator** -- calls pm-core::create_market (or pm-resolver::create_price_market for composite creation).
- **Trader** -- splits/merges via pm-core, swaps via pm-amm, places/fills orders via pm-orderbook, buys/sells via pm-router.
- **Liquidity provider** -- adds/removes AMM liquidity (pm-amm), deposits into orderbook pools (pm-orderbook), deposits into bootstrap vault (pm-router).
- **Resolver** -- the pubkey authorized to resolve a market. For oracle markets, pm-resolver's PDA acts as resolver. For authority markets, a trusted signer.
- **Oracle** -- Pyth or Switchboard price feed accounts, read by pm-resolver.
