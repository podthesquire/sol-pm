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

async function getTokenBalance(
  provider: anchor.AnchorProvider,
  account: PublicKey
): Promise<number> {
  const info = await provider.connection.getAccountInfo(account);
  if (!info) return 0;
  return Number(info.data.readBigUInt64LE(64));
}

// ---------- PDA derivation ----------

const RESOLVER_PROGRAM_ID = new PublicKey(
  "4FruEU3tx21AAvYNFjnChidJ2TqmJeumsWjxTEsJYFDt"
);
const CORE_PROGRAM_ID = new PublicKey(
  "9dikrEFTsLTAHT9ncHZbhwtAfwyWeJtNULtnph1xFABc"
);

function findConditionPda(market: PublicKey): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("condition"), market.toBuffer()],
    RESOLVER_PROGRAM_ID
  );
}

function findSolFactoryPda(): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("sol_factory")],
    RESOLVER_PROGRAM_ID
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

describe("pm-resolver", () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const pmResolver = anchor.workspace.PmResolver as Program;
  const pmCore = anchor.workspace.PmCore as Program;
  const authority = (provider.wallet as anchor.Wallet).payer;

  let usdcMint: Keypair;

  before(async () => {
    usdcMint = await createMint(provider, authority.publicKey, 6);
  });

  describe("register_condition", () => {
    let marketId: BN;
    let marketPda: PublicKey;
    let conditionPda: PublicKey;
    let yesMintPda: PublicKey;
    let noMintPda: PublicKey;
    let vaultPda: PublicKey;

    before(async () => {
      marketId = new BN(700);
      const [mPda] = findMarketPda(marketId);
      marketPda = mPda;
      [yesMintPda] = findYesMintPda(marketPda);
      [noMintPda] = findNoMintPda(marketPda);
      [vaultPda] = findCoreVaultPda(marketPda);
      [conditionPda] = findConditionPda(marketPda);

      // Create a market with pm-resolver's PDA as the resolver
      // For authority mode, the resolver is just the authority signer
      const closeTime = new BN(Math.floor(Date.now() / 1000) + 7200);
      await pmCore.methods
        .createMarket(
          marketId,
          closeTime,
          authority.publicKey, // resolver = authority for authority mode
          true,
          false,
          new BN(100)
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
    });

    it("registers an authority condition for a market", async () => {
      // Authority condition type = 2 (PriceFeed=0, Ratio=1, Authority=2)
      await pmResolver.methods
        .registerCondition(
          { authority: {} }, // condition_type enum variant
          null, // oracle_feed_a (not needed for authority)
          null, // oracle_feed_b
          new BN(0), // threshold (not used)
          { eq: {} } // comparison (not used for authority, but required)
        )
        .accounts({
          authority: authority.publicKey,
          market: marketPda,
          condition: conditionPda,
          systemProgram: SystemProgram.programId,
        })
        .rpc();

      const condition = await pmResolver.account.oracleCondition.fetch(
        conditionPda
      );
      expect(condition.market.toBase58()).to.equal(marketPda.toBase58());
      expect(condition.resolved).to.equal(false);
    });
  });

  describe("resolve_market (authority mode)", () => {
    let marketId: BN;
    let marketPda: PublicKey;
    let conditionPda: PublicKey;
    let yesMintPda: PublicKey;
    let noMintPda: PublicKey;
    let vaultPda: PublicKey;
    let resolverUsdcAccount: Keypair;

    before(async () => {
      marketId = new BN(701);
      const [mPda] = findMarketPda(marketId);
      marketPda = mPda;
      [yesMintPda] = findYesMintPda(marketPda);
      [noMintPda] = findNoMintPda(marketPda);
      [vaultPda] = findCoreVaultPda(marketPda);
      [conditionPda] = findConditionPda(marketPda);

      resolverUsdcAccount = await createTokenAccount(
        provider,
        usdcMint.publicKey,
        authority.publicKey
      );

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
          collateralVault: vaultPda,
          tokenProgram: TOKEN_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .rpc();

      // Register authority condition
      await pmResolver.methods
        .registerCondition(
          { authority: {} },
          null,
          null,
          new BN(0),
          { eq: {} }
        )
        .accounts({
          authority: authority.publicKey,
          market: marketPda,
          condition: conditionPda,
          systemProgram: SystemProgram.programId,
        })
        .rpc();
    });

    it("resolves a market via authority decision", async () => {
      await pmResolver.methods
        .resolveMarket(true) // outcome = YES
        .accounts({
          authority: authority.publicKey,
          market: marketPda,
          condition: conditionPda,
          collateralVault: vaultPda,
          resolverCollateral: resolverUsdcAccount.publicKey,
          coreProgram: CORE_PROGRAM_ID,
          tokenProgram: TOKEN_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .rpc();

      const condition = await pmResolver.account.oracleCondition.fetch(
        conditionPda
      );
      expect(condition.resolved).to.equal(true);

      const market = await pmCore.account.market.fetch(marketPda);
      expect(market.resolved).to.equal(true);
      expect(market.outcome).to.equal(true);
    });

    it("rejects double resolution", async () => {
      try {
        await pmResolver.methods
          .resolveMarket(false)
          .accounts({
            authority: authority.publicKey,
            market: marketPda,
            condition: conditionPda,
            collateralVault: vaultPda,
            resolverCollateral: resolverUsdcAccount.publicKey,
            coreProgram: CORE_PROGRAM_ID,
            tokenProgram: TOKEN_PROGRAM_ID,
            systemProgram: SystemProgram.programId,
          })
          .rpc();
        expect.fail("Should have thrown on double resolution");
      } catch (err: any) {
        expect(err.toString()).to.match(/AlreadyResolved|MarketAlreadyResolved/);
      }
    });
  });

  describe("create_price_market", () => {
    it("creates a market and registers a price feed condition in one instruction", async () => {
      const marketId = new BN(702);
      const [marketPda] = findMarketPda(marketId);
      const [yesMintPda] = findYesMintPda(marketPda);
      const [noMintPda] = findNoMintPda(marketPda);
      const [vaultPda] = findCoreVaultPda(marketPda);
      const [conditionPda] = findConditionPda(marketPda);

      const closeTime = new BN(Math.floor(Date.now() / 1000) + 7200);
      // Use a dummy feed address for localnet testing
      const dummyFeed = Keypair.generate().publicKey;
      const threshold = new BN(100_000_000); // $100 in 6-decimal representation

      await pmResolver.methods
        .createPriceMarket(
          marketId,
          closeTime,
          new BN(100), // resolver_fee_bps
          dummyFeed, // oracle_feed
          threshold,
          { gt: {} } // comparison: price > threshold => YES
        )
        .accounts({
          authority: authority.publicKey,
          market: marketPda,
          collateralMint: usdcMint.publicKey,
          yesMint: yesMintPda,
          noMint: noMintPda,
          collateralVault: vaultPda,
          condition: conditionPda,
          coreProgram: CORE_PROGRAM_ID,
          tokenProgram: TOKEN_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .rpc();

      // Verify both market and condition were created
      const market = await pmCore.account.market.fetch(marketPda);
      expect(market.marketId.toNumber()).to.equal(702);
      expect(market.resolved).to.equal(false);

      const condition = await pmResolver.account.oracleCondition.fetch(
        conditionPda
      );
      expect(condition.market.toBase58()).to.equal(marketPda.toBase58());
      expect(condition.resolved).to.equal(false);
    });
  });
});
