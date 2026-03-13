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

async function mintTo(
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

const ORDERBOOK_PROGRAM_ID = new PublicKey(
  "5AtUShLVGuJCEnSaVYWoFV61RAgv39LQCdZ5DemEsoDv"
);

function findOrderPoolPda(
  market: PublicKey,
  side: number, // 0 = ask, 1 = bid
  priceBps: number
): [PublicKey, number] {
  const sideBuf = Buffer.from([side]);
  const priceBuf = Buffer.alloc(2);
  priceBuf.writeUInt16LE(priceBps);
  return PublicKey.findProgramAddressSync(
    [Buffer.from("order_pool"), market.toBuffer(), sideBuf, priceBuf],
    ORDERBOOK_PROGRAM_ID
  );
}

function findPoolVaultPda(pool: PublicKey): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("pool_vault"), pool.toBuffer()],
    ORDERBOOK_PROGRAM_ID
  );
}

function findProceedsVaultPda(pool: PublicKey): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("proceeds_vault"), pool.toBuffer()],
    ORDERBOOK_PROGRAM_ID
  );
}

function findUserDepositPda(
  pool: PublicKey,
  user: PublicKey
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("user_deposit"), pool.toBuffer(), user.toBuffer()],
    ORDERBOOK_PROGRAM_ID
  );
}

// Core program PDAs (for market setup)
const CORE_PROGRAM_ID = new PublicKey(
  "9dikrEFTsLTAHT9ncHZbhwtAfwyWeJtNULtnph1xFABc"
);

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

function findVaultPda(market: PublicKey): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("vault"), market.toBuffer()],
    CORE_PROGRAM_ID
  );
}

// ---------- Test suite ----------

describe("pm-orderbook", () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const pmOrderbook = anchor.workspace.PmOrderbook as Program;
  const pmCore = anchor.workspace.PmCore as Program;
  const authority = (provider.wallet as anchor.Wallet).payer;

  let usdcMint: Keypair;
  let marketId: BN;
  let marketPda: PublicKey;
  let yesMintPda: PublicKey;
  let noMintPda: PublicKey;
  let vaultPda: PublicKey;

  // User token accounts
  let userUsdcAccount: Keypair;
  let userYesAccount: Keypair;
  let userNoAccount: Keypair;

  // Orderbook state
  let askPoolPda: PublicKey;
  let askPoolVaultPda: PublicKey;
  let askProceedsVaultPda: PublicKey;
  let bidPoolPda: PublicKey;
  let bidPoolVaultPda: PublicKey;
  let bidProceedsVaultPda: PublicKey;
  let userDepositAskPda: PublicKey;
  let userDepositBidPda: PublicKey;

  const ASK_PRICE_BPS = 6000; // 60 cents
  const BID_PRICE_BPS = 4000; // 40 cents
  const SPLIT_AMOUNT = 10_000_000; // 10 USDC
  const DEPOSIT_AMOUNT = 5_000_000;

  before(async () => {
    usdcMint = await createMint(provider, authority.publicKey, 6);
    marketId = new BN(500);

    const [mPda] = findMarketPda(marketId);
    marketPda = mPda;
    [yesMintPda] = findYesMintPda(marketPda);
    [noMintPda] = findNoMintPda(marketPda);
    [vaultPda] = findVaultPda(marketPda);

    // Create market via pm-core
    const closeTime = new BN(Math.floor(Date.now() / 1000) + 7200);
    await pmCore.methods
      .createMarket(
        marketId,
        closeTime,
        authority.publicKey,
        true,
        false,
        new BN(0)
      )
      .accounts({
        authority: authority.publicKey,
        market: marketPda,
        collateralMint: usdcMint.publicKey,
        yesMint: yesMintPda,
        noMint: noMintPda,
        collateralVault: vaultPda,
        tokenProgram: TOKEN_PROGRAM_ID,
        systemProgram: SystemProgram.programId,
      })
      .rpc();

    // Create user token accounts and fund with USDC
    userUsdcAccount = await createTokenAccount(
      provider,
      usdcMint.publicKey,
      authority.publicKey
    );
    await mintTo(
      provider,
      usdcMint.publicKey,
      userUsdcAccount.publicKey,
      authority,
      SPLIT_AMOUNT * 2
    );

    // Split to get YES/NO tokens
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
        collateralVault: vaultPda,
        userCollateral: userUsdcAccount.publicKey,
        yesMint: yesMintPda,
        noMint: noMintPda,
        userYes: userYesAccount.publicKey,
        userNo: userNoAccount.publicKey,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .rpc();

    // Derive orderbook PDAs
    [askPoolPda] = findOrderPoolPda(marketPda, 0, ASK_PRICE_BPS);
    [askPoolVaultPda] = findPoolVaultPda(askPoolPda);
    [askProceedsVaultPda] = findProceedsVaultPda(askPoolPda);
    [bidPoolPda] = findOrderPoolPda(marketPda, 1, BID_PRICE_BPS);
    [bidPoolVaultPda] = findPoolVaultPda(bidPoolPda);
    [bidProceedsVaultPda] = findProceedsVaultPda(bidPoolPda);
    [userDepositAskPda] = findUserDepositPda(askPoolPda, authority.publicKey);
    [userDepositBidPda] = findUserDepositPda(bidPoolPda, authority.publicKey);
  });

  describe("create_ask_pool", () => {
    it("creates an ask pool at a price level", async () => {
      const deadline = new BN(Math.floor(Date.now() / 1000) + 3600);

      await pmOrderbook.methods
        .createAskPool(new BN(ASK_PRICE_BPS), deadline)
        .accounts({
          payer: authority.publicKey,
          market: marketPda,
          shareMint: yesMintPda,
          orderPool: askPoolPda,
          poolVault: askPoolVaultPda,
          proceedsVault: askProceedsVaultPda,
          proceedsMint: usdcMint.publicKey,
          tokenProgram: TOKEN_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .rpc();

      const poolAccount = await pmOrderbook.account.orderPool.fetch(
        askPoolPda
      );
      expect(poolAccount.market.toBase58()).to.equal(marketPda.toBase58());
      expect(poolAccount.priceBps).to.equal(ASK_PRICE_BPS);
      expect(poolAccount.totalAmount.toNumber()).to.equal(0);
      expect(poolAccount.filledAmount.toNumber()).to.equal(0);
    });
  });

  describe("create_bid_pool", () => {
    it("creates a bid pool at a price level", async () => {
      const deadline = new BN(Math.floor(Date.now() / 1000) + 3600);

      await pmOrderbook.methods
        .createBidPool(new BN(BID_PRICE_BPS), deadline)
        .accounts({
          payer: authority.publicKey,
          market: marketPda,
          shareMint: yesMintPda,
          orderPool: bidPoolPda,
          poolVault: bidPoolVaultPda,
          proceedsVault: bidProceedsVaultPda,
          proceedsMint: usdcMint.publicKey,
          tokenProgram: TOKEN_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .rpc();

      const poolAccount = await pmOrderbook.account.orderPool.fetch(
        bidPoolPda
      );
      expect(poolAccount.market.toBase58()).to.equal(marketPda.toBase58());
      expect(poolAccount.priceBps).to.equal(BID_PRICE_BPS);
    });
  });

  describe("deposit", () => {
    it("deposits YES tokens into ask pool", async () => {
      await pmOrderbook.methods
        .deposit(new BN(DEPOSIT_AMOUNT))
        .accounts({
          user: authority.publicKey,
          orderPool: askPoolPda,
          poolVault: askPoolVaultPda,
          userTokenAccount: userYesAccount.publicKey,
          userDeposit: userDepositAskPda,
          tokenProgram: TOKEN_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .rpc();

      const poolAccount = await pmOrderbook.account.orderPool.fetch(
        askPoolPda
      );
      expect(poolAccount.totalAmount.toNumber()).to.equal(DEPOSIT_AMOUNT);

      const userDeposit = await pmOrderbook.account.userDeposit.fetch(
        userDepositAskPda
      );
      expect(userDeposit.amount.toNumber()).to.equal(DEPOSIT_AMOUNT);
    });

    it("deposits USDC into bid pool", async () => {
      await pmOrderbook.methods
        .deposit(new BN(DEPOSIT_AMOUNT))
        .accounts({
          user: authority.publicKey,
          orderPool: bidPoolPda,
          poolVault: bidPoolVaultPda,
          userTokenAccount: userUsdcAccount.publicKey,
          userDeposit: userDepositBidPda,
          tokenProgram: TOKEN_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .rpc();

      const poolAccount = await pmOrderbook.account.orderPool.fetch(
        bidPoolPda
      );
      expect(poolAccount.totalAmount.toNumber()).to.equal(DEPOSIT_AMOUNT);
    });
  });

  describe("fill", () => {
    it("fills against ask pool (taker buys shares with USDC)", async () => {
      // Taker is the same user here for simplicity
      const fillAmount = 1_000_000;

      await pmOrderbook.methods
        .fill(new BN(fillAmount))
        .accounts({
          taker: authority.publicKey,
          orderPool: askPoolPda,
          poolVault: askPoolVaultPda,
          proceedsVault: askProceedsVaultPda,
          takerSendAccount: userUsdcAccount.publicKey,
          takerReceiveAccount: userYesAccount.publicKey,
          tokenProgram: TOKEN_PROGRAM_ID,
        })
        .rpc();

      const poolAccount = await pmOrderbook.account.orderPool.fetch(
        askPoolPda
      );
      expect(poolAccount.filledAmount.toNumber()).to.equal(fillAmount);
    });
  });

  describe("withdraw", () => {
    it("withdraws unfilled tokens from ask pool", async () => {
      const withdrawAmount = 1_000_000;

      await pmOrderbook.methods
        .withdraw(new BN(withdrawAmount))
        .accounts({
          user: authority.publicKey,
          orderPool: askPoolPda,
          poolVault: askPoolVaultPda,
          userTokenAccount: userYesAccount.publicKey,
          userDeposit: userDepositAskPda,
          tokenProgram: TOKEN_PROGRAM_ID,
        })
        .rpc();

      const userDeposit = await pmOrderbook.account.userDeposit.fetch(
        userDepositAskPda
      );
      expect(userDeposit.amount.toNumber()).to.be.lessThan(DEPOSIT_AMOUNT);
    });
  });

  describe("claim_proceeds", () => {
    it("claims fill proceeds from ask pool", async () => {
      const usdcBefore = await getTokenBalance(
        provider,
        userUsdcAccount.publicKey
      );

      await pmOrderbook.methods
        .claimProceeds()
        .accounts({
          user: authority.publicKey,
          orderPool: askPoolPda,
          proceedsVault: askProceedsVaultPda,
          userTokenAccount: userUsdcAccount.publicKey,
          userDeposit: userDepositAskPda,
          tokenProgram: TOKEN_PROGRAM_ID,
        })
        .rpc();

      const usdcAfter = await getTokenBalance(
        provider,
        userUsdcAccount.publicKey
      );
      expect(usdcAfter).to.be.greaterThan(usdcBefore);

      // Accumulator snapshot should be updated
      const userDeposit = await pmOrderbook.account.userDeposit.fetch(
        userDepositAskPda
      );
      expect(userDeposit.accumulatorSnapshot.toString()).to.not.equal("0");
    });
  });
});
