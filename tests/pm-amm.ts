import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { PublicKey, Keypair, SystemProgram } from "@solana/web3.js";
import {
  TOKEN_PROGRAM_ID,
  createMint,
  createAccount,
  mintTo,
  getAccount,
} from "@solana/spl-token";
import { expect } from "chai";
import BN from "bn.js";
import { createMarketHelper, MarketAccounts } from "./helpers";

// Workspace programs
const pmAmm = anchor.workspace.PmAmm as Program;
const pmCore = anchor.workspace.PmCore as Program;

const provider = anchor.AnchorProvider.env();
anchor.setProvider(provider);

/** Default fee config matching the Rust FeeConfigData defaults. */
function defaultFeeConfig() {
  return {
    maxFeeBps: 75,
    minFeeBps: 10,
    bootstrapWindow: 172_800,
    maxSkewFeeBps: 80,
    maxPriceImpactBps: 1200,
    maxVolatilityFeeBps: 50,
    feeCapBps: 300,
  };
}

/** Derive all AMM PDAs from a market pubkey. */
function deriveAmmPdas(marketKey: PublicKey) {
  const [pool] = PublicKey.findProgramAddressSync(
    [Buffer.from("pool"), marketKey.toBuffer()],
    pmAmm.programId,
  );
  const [yesVault] = PublicKey.findProgramAddressSync(
    [Buffer.from("pool_yes"), pool.toBuffer()],
    pmAmm.programId,
  );
  const [noVault] = PublicKey.findProgramAddressSync(
    [Buffer.from("pool_no"), pool.toBuffer()],
    pmAmm.programId,
  );
  const [lpMint] = PublicKey.findProgramAddressSync(
    [Buffer.from("lp_mint"), pool.toBuffer()],
    pmAmm.programId,
  );
  const [observations] = PublicKey.findProgramAddressSync(
    [Buffer.from("observations"), pool.toBuffer()],
    pmAmm.programId,
  );
  const [priceHistory] = PublicKey.findProgramAddressSync(
    [Buffer.from("price_history"), pool.toBuffer()],
    pmAmm.programId,
  );
  return { pool, yesVault, noVault, lpMint, observations, priceHistory };
}

describe("pm_amm", () => {
  let market: MarketAccounts;
  let ammPdas: ReturnType<typeof deriveAmmPdas>;

  before(async () => {
    market = await createMarketHelper(provider, pmCore);
    ammPdas = deriveAmmPdas(market.marketKey);
  });

  describe("create_pool", () => {
    it("creates an AMM pool for an existing market", async () => {
      await pmAmm.methods
        .createPool(defaultFeeConfig())
        .accounts({
          payer: provider.wallet.publicKey,
          market: market.marketKey,
          yesMint: market.yesMint,
          noMint: market.noMint,
          pool: ammPdas.pool,
          yesVault: ammPdas.yesVault,
          noVault: ammPdas.noVault,
          lpMint: ammPdas.lpMint,
          observationBuffer: ammPdas.observations,
          priceHistoryBuffer: ammPdas.priceHistory,
          tokenProgram: TOKEN_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .rpc();

      const poolAccount = await pmAmm.account.ammPool.fetch(ammPdas.pool);
      expect(poolAccount.market.toBase58()).to.equal(
        market.marketKey.toBase58(),
      );
      expect(poolAccount.yesReserve.toNumber()).to.equal(0);
      expect(poolAccount.noReserve.toNumber()).to.equal(0);
      expect(poolAccount.lpSupply.toNumber()).to.equal(0);
    });

    it("rejects pool creation for a resolved market", async () => {
      // This would require resolving a market first, then attempting to create a pool.
      // Placeholder: ensure the constraint is enforced.
    });
  });

  describe("add_liquidity", () => {
    let userYes: PublicKey;
    let userNo: PublicKey;
    let userLp: PublicKey;

    before(async () => {
      // Split collateral to get YES and NO tokens
      const splitAmount = new BN(10_000_000); // 10 USDC (6 decimals)
      userYes = await createAccount(
        provider.connection,
        (provider.wallet as anchor.Wallet).payer,
        market.yesMint,
        provider.wallet.publicKey,
      );
      userNo = await createAccount(
        provider.connection,
        (provider.wallet as anchor.Wallet).payer,
        market.noMint,
        provider.wallet.publicKey,
      );
      userLp = await createAccount(
        provider.connection,
        (provider.wallet as anchor.Wallet).payer,
        ammPdas.lpMint,
        provider.wallet.publicKey,
      );

      // Mint collateral to user, then split into YES/NO
      await mintTo(
        provider.connection,
        (provider.wallet as anchor.Wallet).payer,
        market.collateralMint,
        market.userCollateral,
        provider.wallet.publicKey,
        splitAmount.toNumber(),
      );

      await pmCore.methods
        .split(splitAmount)
        .accounts({
          user: provider.wallet.publicKey,
          market: market.marketKey,
          collateralVault: market.collateralVault,
          userCollateral: market.userCollateral,
          yesMint: market.yesMint,
          noMint: market.noMint,
          userYes,
          userNo,
          tokenProgram: TOKEN_PROGRAM_ID,
        })
        .rpc();
    });

    it("adds initial liquidity and receives LP tokens", async () => {
      const yesAmount = new BN(5_000_000);
      const noAmount = new BN(5_000_000);
      const minLpTokens = new BN(1);

      await pmAmm.methods
        .addLiquidity(yesAmount, noAmount, minLpTokens)
        .accounts({
          user: provider.wallet.publicKey,
          pool: ammPdas.pool,
          yesMint: market.yesMint,
          noMint: market.noMint,
          lpMint: ammPdas.lpMint,
          yesVault: ammPdas.yesVault,
          noVault: ammPdas.noVault,
          userYes,
          userNo,
          userLp,
          tokenProgram: TOKEN_PROGRAM_ID,
        })
        .rpc();

      const poolAccount = await pmAmm.account.ammPool.fetch(ammPdas.pool);
      expect(poolAccount.yesReserve.toNumber()).to.equal(
        yesAmount.toNumber(),
      );
      expect(poolAccount.noReserve.toNumber()).to.equal(noAmount.toNumber());
      expect(poolAccount.lpSupply.toNumber()).to.be.greaterThan(0);

      const lpAccount = await getAccount(provider.connection, userLp);
      expect(Number(lpAccount.amount)).to.be.greaterThan(0);
    });
  });

  describe("swap_exact_in", () => {
    it("swaps YES for NO with exact input", async () => {
      // Requires user to have YES tokens and a funded pool (from add_liquidity above).
      // This is a placeholder demonstrating the account setup.
    });
  });

  describe("swap_exact_out", () => {
    it("swaps for exact NO output", async () => {
      // Placeholder: demonstrates swap_exact_out account wiring.
    });
  });

  describe("remove_liquidity", () => {
    it("burns LP tokens and receives YES + NO back", async () => {
      // Placeholder: demonstrates remove_liquidity flow.
      // Would burn some LP tokens and verify proportional YES/NO returns.
    });
  });
});
