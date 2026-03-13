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

const ROUTER_PROGRAM_ID = new PublicKey(
  "9jsyndsMRXX5pkLRNhZ7eomDKPMh8fnjADdRmjyWr8fL"
);
const CORE_PROGRAM_ID = new PublicKey(
  "9dikrEFTsLTAHT9ncHZbhwtAfwyWeJtNULtnph1xFABc"
);

function findBootstrapPda(market: PublicKey): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("bootstrap"), market.toBuffer()],
    ROUTER_PROGRAM_ID
  );
}

function findVaultPosPda(
  market: PublicKey,
  user: PublicKey
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("vault_pos"), market.toBuffer(), user.toBuffer()],
    ROUTER_PROGRAM_ID
  );
}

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

// ---------- Test suite ----------

describe("pm-router", () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const pmRouter = anchor.workspace.PmRouter as Program;
  const pmCore = anchor.workspace.PmCore as Program;
  const authority = (provider.wallet as anchor.Wallet).payer;

  let usdcMint: Keypair;
  let marketId: BN;
  let marketPda: PublicKey;
  let yesMintPda: PublicKey;
  let noMintPda: PublicKey;
  let coreVaultPda: PublicKey;

  let bootstrapPda: PublicKey;
  let vaultPosPda: PublicKey;

  let userUsdcAccount: Keypair;
  let userYesAccount: Keypair;
  let userNoAccount: Keypair;

  const SPLIT_AMOUNT = 20_000_000; // 20 USDC
  const VAULT_DEPOSIT = 5_000_000;

  before(async () => {
    usdcMint = await createMint(provider, authority.publicKey, 6);
    marketId = new BN(600);

    const [mPda] = findMarketPda(marketId);
    marketPda = mPda;
    [yesMintPda] = findYesMintPda(marketPda);
    [noMintPda] = findNoMintPda(marketPda);
    [coreVaultPda] = findCoreVaultPda(marketPda);

    // Create market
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
        collateralVault: coreVaultPda,
        tokenProgram: TOKEN_PROGRAM_ID,
        systemProgram: SystemProgram.programId,
      })
      .rpc();

    // Fund and split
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
      SPLIT_AMOUNT * 2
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

    // Derive router PDAs
    [bootstrapPda] = findBootstrapPda(marketPda);
    [vaultPosPda] = findVaultPosPda(marketPda, authority.publicKey);
  });

  describe("deposit_vault", () => {
    it("deposits YES/NO tokens into bootstrap vault and receives LP shares", async () => {
      await pmRouter.methods
        .depositVault(new BN(VAULT_DEPOSIT), new BN(VAULT_DEPOSIT))
        .accounts({
          user: authority.publicKey,
          market: marketPda,
          bootstrap: bootstrapPda,
          vaultPos: vaultPosPda,
          yesMint: yesMintPda,
          noMint: noMintPda,
          userYes: userYesAccount.publicKey,
          userNo: userNoAccount.publicKey,
          tokenProgram: TOKEN_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .rpc();

      const vault = await pmRouter.account.bootstrapVault.fetch(bootstrapPda);
      expect(vault.market.toBase58()).to.equal(marketPda.toBase58());
      expect(vault.totalLpShares.toNumber()).to.be.greaterThan(0);

      const pos = await pmRouter.account.userVaultPosition.fetch(vaultPosPda);
      expect(pos.lpShares.toNumber()).to.be.greaterThan(0);
    });
  });

  describe("withdraw_vault", () => {
    it("burns LP shares and returns proportional YES/NO tokens", async () => {
      const yesBefore = await getTokenBalance(
        provider,
        userYesAccount.publicKey
      );
      const withdrawShares = new BN(1_000_000);

      await pmRouter.methods
        .withdrawVault(withdrawShares)
        .accounts({
          user: authority.publicKey,
          market: marketPda,
          bootstrap: bootstrapPda,
          vaultPos: vaultPosPda,
          yesMint: yesMintPda,
          noMint: noMintPda,
          userYes: userYesAccount.publicKey,
          userNo: userNoAccount.publicKey,
          tokenProgram: TOKEN_PROGRAM_ID,
        })
        .rpc();

      const yesAfter = await getTokenBalance(
        provider,
        userYesAccount.publicKey
      );
      expect(yesAfter).to.be.greaterThan(yesBefore);

      const pos = await pmRouter.account.userVaultPosition.fetch(vaultPosPda);
      expect(pos.lpShares.toNumber()).to.be.greaterThan(0); // Still has remaining shares
    });
  });

  describe("buy", () => {
    it("buys YES tokens via OTC vault or split fallback", async () => {
      const yesBefore = await getTokenBalance(
        provider,
        userYesAccount.publicKey
      );
      const buyAmount = new BN(1_000_000);

      await pmRouter.methods
        .buy(buyAmount, true) // amount, want_yes
        .accounts({
          user: authority.publicKey,
          market: marketPda,
          bootstrap: bootstrapPda,
          coreVault: coreVaultPda,
          yesMint: yesMintPda,
          noMint: noMintPda,
          userCollateral: userUsdcAccount.publicKey,
          userYes: userYesAccount.publicKey,
          userNo: userNoAccount.publicKey,
          tokenProgram: TOKEN_PROGRAM_ID,
          coreProgram: CORE_PROGRAM_ID,
        })
        .rpc();

      const yesAfter = await getTokenBalance(
        provider,
        userYesAccount.publicKey
      );
      expect(yesAfter).to.be.greaterThan(yesBefore);
    });
  });

  describe("sell", () => {
    it("sells YES tokens via OTC vault or merge fallback", async () => {
      const usdcBefore = await getTokenBalance(
        provider,
        userUsdcAccount.publicKey
      );
      const sellAmount = new BN(500_000);

      await pmRouter.methods
        .sell(sellAmount, true) // amount, selling_yes
        .accounts({
          user: authority.publicKey,
          market: marketPda,
          bootstrap: bootstrapPda,
          coreVault: coreVaultPda,
          yesMint: yesMintPda,
          noMint: noMintPda,
          userCollateral: userUsdcAccount.publicKey,
          userYes: userYesAccount.publicKey,
          userNo: userNoAccount.publicKey,
          tokenProgram: TOKEN_PROGRAM_ID,
          coreProgram: CORE_PROGRAM_ID,
        })
        .rpc();

      const usdcAfter = await getTokenBalance(
        provider,
        userUsdcAccount.publicKey
      );
      expect(usdcAfter).to.be.greaterThan(usdcBefore);
    });
  });

  describe("rebalance", () => {
    it("merges paired YES+NO in vault via CPI to pm-core", async () => {
      const vault = await pmRouter.account.bootstrapVault.fetch(bootstrapPda);
      const yesInventory = vault.yesInventory.toNumber();
      const noInventory = vault.noInventory.toNumber();

      // Only rebalance if both sides have inventory
      if (yesInventory > 0 && noInventory > 0) {
        await pmRouter.methods
          .rebalance()
          .accounts({
            authority: authority.publicKey,
            market: marketPda,
            bootstrap: bootstrapPda,
            coreVault: coreVaultPda,
            yesMint: yesMintPda,
            noMint: noMintPda,
            tokenProgram: TOKEN_PROGRAM_ID,
            coreProgram: CORE_PROGRAM_ID,
          })
          .rpc();

        const vaultAfter = await pmRouter.account.bootstrapVault.fetch(
          bootstrapPda
        );
        const minBefore = Math.min(yesInventory, noInventory);
        // After merge, the smaller side should be zero (or close)
        const minAfter = Math.min(
          vaultAfter.yesInventory.toNumber(),
          vaultAfter.noInventory.toNumber()
        );
        expect(minAfter).to.be.lessThan(minBefore);
      }
    });
  });

  describe("claim_rewards", () => {
    it("claims accumulated MasterChef rewards", async () => {
      const yesBefore = await getTokenBalance(
        provider,
        userYesAccount.publicKey
      );

      await pmRouter.methods
        .claimRewards()
        .accounts({
          user: authority.publicKey,
          market: marketPda,
          bootstrap: bootstrapPda,
          vaultPos: vaultPosPda,
          yesMint: yesMintPda,
          noMint: noMintPda,
          userYes: userYesAccount.publicKey,
          userNo: userNoAccount.publicKey,
          tokenProgram: TOKEN_PROGRAM_ID,
        })
        .rpc();

      // Rewards may be zero if no fills have occurred through the vault,
      // but the instruction should succeed without error.
      const pos = await pmRouter.account.userVaultPosition.fetch(vaultPosPda);
      expect(pos.user.toBase58()).to.equal(authority.publicKey.toBase58());
    });
  });
});
