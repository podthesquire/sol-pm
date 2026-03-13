import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import {
  PublicKey,
  Keypair,
  SystemProgram,
  Transaction,
  TransactionInstruction,
} from "@solana/web3.js";
import { expect } from "chai";
import BN from "bn.js";

// SPL Token constants
const TOKEN_PROGRAM_ID = new PublicKey(
  "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA"
);
const MINT_SIZE = 82;
const ACCOUNT_SIZE = 165;

// Program IDs
const CORE_PROGRAM_ID = new PublicKey(
  "9dikrEFTsLTAHT9ncHZbhwtAfwyWeJtNULtnph1xFABc"
);
const AMM_PROGRAM_ID = new PublicKey(
  "6zmapSbzauK9tMi9X47DQLYPLUhyHREXHaqeerMGCp37"
);

// ---------- SPL Token raw instruction builders ----------

function createInitializeMintIx(
  mint: PublicKey,
  decimals: number,
  mintAuthority: PublicKey,
  freezeAuthority: PublicKey | null
): TransactionInstruction {
  const data = Buffer.alloc(67);
  data.writeUInt8(0, 0);
  data.writeUInt8(decimals, 1);
  mintAuthority.toBuffer().copy(data, 2);
  if (freezeAuthority) {
    data.writeUInt8(1, 34);
    freezeAuthority.toBuffer().copy(data, 35);
  } else {
    data.writeUInt8(0, 34);
  }
  return new TransactionInstruction({
    keys: [
      { pubkey: mint, isSigner: false, isWritable: true },
      {
        pubkey: new PublicKey("SysvarRent111111111111111111111111111111111"),
        isSigner: false,
        isWritable: false,
      },
    ],
    programId: TOKEN_PROGRAM_ID,
    data,
  });
}

function createInitializeAccountIx(
  account: PublicKey,
  mint: PublicKey,
  owner: PublicKey
): TransactionInstruction {
  const data = Buffer.alloc(1);
  data.writeUInt8(1, 0);
  return new TransactionInstruction({
    keys: [
      { pubkey: account, isSigner: false, isWritable: true },
      { pubkey: mint, isSigner: false, isWritable: false },
      { pubkey: owner, isSigner: false, isWritable: false },
      {
        pubkey: new PublicKey("SysvarRent111111111111111111111111111111111"),
        isSigner: false,
        isWritable: false,
      },
    ],
    programId: TOKEN_PROGRAM_ID,
    data,
  });
}

function createMintToIx(
  mint: PublicKey,
  destination: PublicKey,
  authority: PublicKey,
  amount: bigint | number
): TransactionInstruction {
  const data = Buffer.alloc(9);
  data.writeUInt8(7, 0);
  data.writeBigUInt64LE(BigInt(amount), 1);
  return new TransactionInstruction({
    keys: [
      { pubkey: mint, isSigner: false, isWritable: true },
      { pubkey: destination, isSigner: false, isWritable: true },
      { pubkey: authority, isSigner: true, isWritable: false },
    ],
    programId: TOKEN_PROGRAM_ID,
    data,
  });
}

async function createMint(
  provider: anchor.AnchorProvider,
  authority: PublicKey,
  decimals: number
): Promise<Keypair> {
  const mint = Keypair.generate();
  const lamports =
    await provider.connection.getMinimumBalanceForRentExemption(MINT_SIZE);
  const tx = new Transaction().add(
    SystemProgram.createAccount({
      fromPubkey: provider.wallet.publicKey,
      newAccountPubkey: mint.publicKey,
      space: MINT_SIZE,
      lamports,
      programId: TOKEN_PROGRAM_ID,
    }),
    createInitializeMintIx(mint.publicKey, decimals, authority, null)
  );
  await provider.sendAndConfirm(tx, [mint]);
  return mint;
}

async function createTokenAccount(
  provider: anchor.AnchorProvider,
  mint: PublicKey,
  owner: PublicKey
): Promise<Keypair> {
  const account = Keypair.generate();
  const lamports =
    await provider.connection.getMinimumBalanceForRentExemption(ACCOUNT_SIZE);
  const tx = new Transaction().add(
    SystemProgram.createAccount({
      fromPubkey: provider.wallet.publicKey,
      newAccountPubkey: account.publicKey,
      space: ACCOUNT_SIZE,
      lamports,
      programId: TOKEN_PROGRAM_ID,
    }),
    createInitializeAccountIx(account.publicKey, mint, owner)
  );
  await provider.sendAndConfirm(tx, [account]);
  return account;
}

async function mintTokens(
  provider: anchor.AnchorProvider,
  mint: PublicKey,
  destination: PublicKey,
  authority: Keypair,
  amount: number
): Promise<void> {
  const tx = new Transaction().add(
    createMintToIx(mint, destination, authority.publicKey, amount)
  );
  await provider.sendAndConfirm(tx, [authority]);
}

async function getTokenBalance(
  provider: anchor.AnchorProvider,
  account: PublicKey
): Promise<number> {
  const info = await provider.connection.getAccountInfo(account);
  if (!info) return 0;
  return Number(info.data.readBigUInt64LE(64));
}

// ---------- PDA derivation ----------

function findMarketPda(marketId: BN): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("market"), marketId.toArrayLike(Buffer, "le", 8)],
    CORE_PROGRAM_ID
  );
}

function findYesMintPda(market: PublicKey): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("yes_mint"), market.toBuffer()],
    CORE_PROGRAM_ID
  );
}

function findNoMintPda(market: PublicKey): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("no_mint"), market.toBuffer()],
    CORE_PROGRAM_ID
  );
}

function findCoreVaultPda(market: PublicKey): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("vault"), market.toBuffer()],
    CORE_PROGRAM_ID
  );
}

function deriveAmmPdas(market: PublicKey) {
  const [pool] = PublicKey.findProgramAddressSync(
    [Buffer.from("pool"), market.toBuffer()],
    AMM_PROGRAM_ID
  );
  const [yesVault] = PublicKey.findProgramAddressSync(
    [Buffer.from("pool_yes"), pool.toBuffer()],
    AMM_PROGRAM_ID
  );
  const [noVault] = PublicKey.findProgramAddressSync(
    [Buffer.from("pool_no"), pool.toBuffer()],
    AMM_PROGRAM_ID
  );
  const [lpMint] = PublicKey.findProgramAddressSync(
    [Buffer.from("lp_mint"), pool.toBuffer()],
    AMM_PROGRAM_ID
  );
  const [observations] = PublicKey.findProgramAddressSync(
    [Buffer.from("observations"), pool.toBuffer()],
    AMM_PROGRAM_ID
  );
  const [priceHistory] = PublicKey.findProgramAddressSync(
    [Buffer.from("price_history"), pool.toBuffer()],
    AMM_PROGRAM_ID
  );
  return { pool, yesVault, noVault, lpMint, observations, priceHistory };
}

// ---------- Integration test suite ----------

describe("Integration: full market lifecycle", () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const pmCore = anchor.workspace.PmCore as Program;
  const pmAmm = anchor.workspace.PmAmm as Program;
  const authority = (provider.wallet as anchor.Wallet).payer;

  let usdcMint: Keypair;
  let marketId: BN;
  let marketPda: PublicKey;
  let yesMintPda: PublicKey;
  let noMintPda: PublicKey;
  let coreVaultPda: PublicKey;
  let ammPdas: ReturnType<typeof deriveAmmPdas>;

  let userUsdcAccount: Keypair;
  let userYesAccount: Keypair;
  let userNoAccount: Keypair;
  let userLpAccount: Keypair;
  let resolverUsdcAccount: Keypair;

  const INITIAL_USDC = 100_000_000; // 100 USDC
  const SPLIT_AMOUNT = 50_000_000; // 50 USDC -> 50 YES + 50 NO
  const LP_AMOUNT = 20_000_000; // 20 YES + 20 NO for LP

  before(async () => {
    usdcMint = await createMint(provider, authority.publicKey, 6);
    marketId = new BN(900);
  });

  it("Step 1: creates a market", async () => {
    const [mPda] = findMarketPda(marketId);
    marketPda = mPda;
    [yesMintPda] = findYesMintPda(marketPda);
    [noMintPda] = findNoMintPda(marketPda);
    [coreVaultPda] = findCoreVaultPda(marketPda);
    ammPdas = deriveAmmPdas(marketPda);

    const closeTime = new BN(Math.floor(Date.now() / 1000) + 7200);

    await pmCore.methods
      .createMarket(
        marketId,
        closeTime,
        authority.publicKey,
        true,
        false,
        new BN(100) // 1% resolver fee
      )
      .accounts({
        authority: authority.publicKey,
        market: marketPda,
        collateralMint: usdcMint.publicKey,
        yesMint: yesMintPda,
        noMint: noMintPda,
        collateralVault: coreVaultPda,
        tokenProgram: TOKEN_PROGRAM_ID,
        systemProgram: SystemProgram.programId,
      })
      .rpc();

    const market = await pmCore.account.market.fetch(marketPda);
    expect(market.marketId.toNumber()).to.equal(900);
    expect(market.resolved).to.equal(false);
  });

  it("Step 2: splits USDC into YES + NO tokens", async () => {
    userUsdcAccount = await createTokenAccount(
      provider,
      usdcMint.publicKey,
      authority.publicKey
    );
    await mintTokens(
      provider,
      usdcMint.publicKey,
      userUsdcAccount.publicKey,
      authority,
      INITIAL_USDC
    );

    userYesAccount = await createTokenAccount(
      provider,
      yesMintPda,
      authority.publicKey
    );
    userNoAccount = await createTokenAccount(
      provider,
      noMintPda,
      authority.publicKey
    );

    await pmCore.methods
      .split(new BN(SPLIT_AMOUNT))
      .accounts({
        user: authority.publicKey,
        market: marketPda,
        collateralVault: coreVaultPda,
        userCollateral: userUsdcAccount.publicKey,
        yesMint: yesMintPda,
        noMint: noMintPda,
        userYes: userYesAccount.publicKey,
        userNo: userNoAccount.publicKey,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .rpc();

    const yesBalance = await getTokenBalance(
      provider,
      userYesAccount.publicKey
    );
    const noBalance = await getTokenBalance(provider, userNoAccount.publicKey);
    expect(yesBalance).to.equal(SPLIT_AMOUNT);
    expect(noBalance).to.equal(SPLIT_AMOUNT);
  });

  it("Step 3: creates AMM pool and adds liquidity", async () => {
    // Create pool
    await pmAmm.methods
      .createPool({
        maxFeeBps: 75,
        minFeeBps: 10,
        bootstrapWindow: 172_800,
        maxSkewFeeBps: 80,
        maxPriceImpactBps: 1200,
        maxVolatilityFeeBps: 50,
        feeCapBps: 300,
      })
      .accounts({
        payer: authority.publicKey,
        market: marketPda,
        yesMint: yesMintPda,
        noMint: noMintPda,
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

    // Create LP token account
    userLpAccount = await createTokenAccount(
      provider,
      ammPdas.lpMint,
      authority.publicKey
    );

    // Add liquidity: 20 YES + 20 NO
    await pmAmm.methods
      .addLiquidity(new BN(LP_AMOUNT), new BN(LP_AMOUNT), new BN(1))
      .accounts({
        user: authority.publicKey,
        pool: ammPdas.pool,
        yesMint: yesMintPda,
        noMint: noMintPda,
        lpMint: ammPdas.lpMint,
        yesVault: ammPdas.yesVault,
        noVault: ammPdas.noVault,
        userYes: userYesAccount.publicKey,
        userNo: userNoAccount.publicKey,
        userLp: userLpAccount.publicKey,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .rpc();

    const pool = await pmAmm.account.ammPool.fetch(ammPdas.pool);
    expect(pool.yesReserve.toNumber()).to.equal(LP_AMOUNT);
    expect(pool.noReserve.toNumber()).to.equal(LP_AMOUNT);
    expect(pool.lpSupply.toNumber()).to.be.greaterThan(0);

    const lpBalance = await getTokenBalance(
      provider,
      userLpAccount.publicKey
    );
    expect(lpBalance).to.be.greaterThan(0);
  });

  it("Step 4: swaps YES for NO on AMM", async () => {
    const noBefore = await getTokenBalance(provider, userNoAccount.publicKey);
    const swapAmount = new BN(2_000_000); // 2 YES tokens

    await pmAmm.methods
      .swapExactIn(swapAmount, new BN(1), true) // amount_in, min_out, yes_to_no
      .accounts({
        user: authority.publicKey,
        pool: ammPdas.pool,
        yesVault: ammPdas.yesVault,
        noVault: ammPdas.noVault,
        userYes: userYesAccount.publicKey,
        userNo: userNoAccount.publicKey,
        priceHistoryBuffer: ammPdas.priceHistory,
        observationBuffer: ammPdas.observations,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .rpc();

    const noAfter = await getTokenBalance(provider, userNoAccount.publicKey);
    expect(noAfter).to.be.greaterThan(noBefore);

    // Pool reserves should reflect the swap
    const pool = await pmAmm.account.ammPool.fetch(ammPdas.pool);
    expect(pool.yesReserve.toNumber()).to.be.greaterThan(LP_AMOUNT);
    expect(pool.noReserve.toNumber()).to.be.lessThan(LP_AMOUNT);
  });

  it("Step 5: resolves market with outcome = YES", async () => {
    resolverUsdcAccount = await createTokenAccount(
      provider,
      usdcMint.publicKey,
      authority.publicKey
    );

    await pmCore.methods
      .resolve(true)
      .accounts({
        resolver: authority.publicKey,
        market: marketPda,
        collateralVault: coreVaultPda,
        resolverCollateral: resolverUsdcAccount.publicKey,
        tokenProgram: TOKEN_PROGRAM_ID,
        systemProgram: SystemProgram.programId,
      })
      .rpc();

    const market = await pmCore.account.market.fetch(marketPda);
    expect(market.resolved).to.equal(true);
    expect(market.outcome).to.equal(true);
  });

  it("Step 6: claims winning YES tokens for USDC payout", async () => {
    const yesBalance = await getTokenBalance(
      provider,
      userYesAccount.publicKey
    );
    const usdcBefore = await getTokenBalance(
      provider,
      userUsdcAccount.publicKey
    );

    // Only claim if user holds YES tokens
    if (yesBalance > 0) {
      await pmCore.methods
        .claim()
        .accounts({
          user: authority.publicKey,
          market: marketPda,
          collateralVault: coreVaultPda,
          userCollateral: userUsdcAccount.publicKey,
          winningMint: yesMintPda,
          userWinning: userYesAccount.publicKey,
          tokenProgram: TOKEN_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .rpc();

      const yesAfter = await getTokenBalance(
        provider,
        userYesAccount.publicKey
      );
      expect(yesAfter).to.equal(0);

      const usdcAfter = await getTokenBalance(
        provider,
        userUsdcAccount.publicKey
      );
      expect(usdcAfter).to.be.greaterThan(usdcBefore);
    }
  });

  it("Step 7: verifies final state consistency", async () => {
    const market = await pmCore.account.market.fetch(marketPda);

    // Market should be resolved with YES outcome
    expect(market.resolved).to.equal(true);
    expect(market.outcome).to.equal(true);

    // YES supply should be zero (all claimed)
    expect(market.yesSupply.toNumber()).to.equal(0);

    // Collateral locked should be zero or near-zero (all distributed)
    expect(market.collateralLocked.toNumber()).to.equal(0);
  });
});
