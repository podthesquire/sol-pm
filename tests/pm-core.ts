import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { PublicKey, Keypair, SystemProgram, Transaction, TransactionInstruction } from "@solana/web3.js";
import { expect } from "chai";
import BN from "bn.js";

// SPL Token constants
const TOKEN_PROGRAM_ID = new PublicKey("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
const MINT_SIZE = 82;
const ACCOUNT_SIZE = 165;

// ---------- SPL Token raw instruction builders (no @solana/spl-token dep) ----------

function createInitializeMintIx(
  mint: PublicKey,
  decimals: number,
  mintAuthority: PublicKey,
  freezeAuthority: PublicKey | null,
): TransactionInstruction {
  const data = Buffer.alloc(67);
  data.writeUInt8(0, 0); // InitializeMint instruction index
  data.writeUInt8(decimals, 1);
  mintAuthority.toBuffer().copy(data, 2);
  if (freezeAuthority) {
    data.writeUInt8(1, 34); // COption::Some
    freezeAuthority.toBuffer().copy(data, 35);
  } else {
    data.writeUInt8(0, 34); // COption::None
  }
  return new TransactionInstruction({
    keys: [
      { pubkey: mint, isSigner: false, isWritable: true },
      { pubkey: new PublicKey("SysvarRent111111111111111111111111111111111"), isSigner: false, isWritable: false },
    ],
    programId: TOKEN_PROGRAM_ID,
    data,
  });
}

function createInitializeAccountIx(
  account: PublicKey,
  mint: PublicKey,
  owner: PublicKey,
): TransactionInstruction {
  const data = Buffer.alloc(1);
  data.writeUInt8(1, 0); // InitializeAccount instruction index
  return new TransactionInstruction({
    keys: [
      { pubkey: account, isSigner: false, isWritable: true },
      { pubkey: mint, isSigner: false, isWritable: false },
      { pubkey: owner, isSigner: false, isWritable: false },
      { pubkey: new PublicKey("SysvarRent111111111111111111111111111111111"), isSigner: false, isWritable: false },
    ],
    programId: TOKEN_PROGRAM_ID,
    data,
  });
}

function createMintToIx(
  mint: PublicKey,
  destination: PublicKey,
  authority: PublicKey,
  amount: bigint | number,
): TransactionInstruction {
  const data = Buffer.alloc(9);
  data.writeUInt8(7, 0); // MintTo instruction index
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

/** Create a mint keypair, allocate, and initialize. Returns the keypair. */
async function createMint(
  provider: anchor.AnchorProvider,
  authority: PublicKey,
  decimals: number,
): Promise<Keypair> {
  const mint = Keypair.generate();
  const lamports = await provider.connection.getMinimumBalanceForRentExemption(MINT_SIZE);
  const tx = new Transaction().add(
    SystemProgram.createAccount({
      fromPubkey: provider.wallet.publicKey,
      newAccountPubkey: mint.publicKey,
      space: MINT_SIZE,
      lamports,
      programId: TOKEN_PROGRAM_ID,
    }),
    createInitializeMintIx(mint.publicKey, decimals, authority, null),
  );
  await provider.sendAndConfirm(tx, [mint]);
  return mint;
}

/** Create a token account keypair, allocate, and initialize. Returns the keypair. */
async function createTokenAccount(
  provider: anchor.AnchorProvider,
  mint: PublicKey,
  owner: PublicKey,
): Promise<Keypair> {
  const account = Keypair.generate();
  const lamports = await provider.connection.getMinimumBalanceForRentExemption(ACCOUNT_SIZE);
  const tx = new Transaction().add(
    SystemProgram.createAccount({
      fromPubkey: provider.wallet.publicKey,
      newAccountPubkey: account.publicKey,
      space: ACCOUNT_SIZE,
      lamports,
      programId: TOKEN_PROGRAM_ID,
    }),
    createInitializeAccountIx(account.publicKey, mint, owner),
  );
  await provider.sendAndConfirm(tx, [account]);
  return account;
}

/** Mint tokens to a token account. */
async function mintTo(
  provider: anchor.AnchorProvider,
  mint: PublicKey,
  destination: PublicKey,
  authority: Keypair,
  amount: number,
): Promise<void> {
  const tx = new Transaction().add(
    createMintToIx(mint, destination, authority.publicKey, amount),
  );
  await provider.sendAndConfirm(tx, [authority]);
}

/** Read token account balance. */
async function getTokenBalance(
  provider: anchor.AnchorProvider,
  account: PublicKey,
): Promise<number> {
  const info = await provider.connection.getAccountInfo(account);
  if (!info) return 0;
  // Token account: offset 64, 8 bytes LE = amount
  return Number(info.data.readBigUInt64LE(64));
}

// ---------- PDA derivation ----------

function findMarketPda(programId: PublicKey, marketId: BN): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("market"), marketId.toArrayLike(Buffer, "le", 8)],
    programId,
  );
}

function findYesMintPda(programId: PublicKey, marketKey: PublicKey): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("yes_mint"), marketKey.toBuffer()],
    programId,
  );
}

function findNoMintPda(programId: PublicKey, marketKey: PublicKey): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("no_mint"), marketKey.toBuffer()],
    programId,
  );
}

function findVaultPda(programId: PublicKey, marketKey: PublicKey): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("vault"), marketKey.toBuffer()],
    programId,
  );
}

// ---------- Test suite ----------

describe("pm-core", () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const program = anchor.workspace.PmCore as Program;
  const authority = (provider.wallet as anchor.Wallet).payer;

  let usdcMint: Keypair;
  let marketId: BN;
  let marketPda: PublicKey;
  let yesMintPda: PublicKey;
  let noMintPda: PublicKey;
  let vaultPda: PublicKey;

  // User token accounts (created per test context)
  let userUsdcAccount: Keypair;
  let userYesAccount: Keypair;
  let userNoAccount: Keypair;
  let resolverUsdcAccount: Keypair;

  const SPLIT_AMOUNT = 1_000_000; // 1 USDC (6 decimals)

  before(async () => {
    // Create a mock USDC mint owned by the authority so we can mint freely
    usdcMint = await createMint(provider, authority.publicKey, 6);
  });

  // ---- Happy-path lifecycle ----

  describe("Full lifecycle", () => {
    before(async () => {
      marketId = new BN(1);
      const [mPda] = findMarketPda(program.programId, marketId);
      marketPda = mPda;
      [yesMintPda] = findYesMintPda(program.programId, marketPda);
      [noMintPda] = findNoMintPda(program.programId, marketPda);
      [vaultPda] = findVaultPda(program.programId, marketPda);

      // Create user token accounts
      userUsdcAccount = await createTokenAccount(provider, usdcMint.publicKey, authority.publicKey);
      resolverUsdcAccount = await createTokenAccount(provider, usdcMint.publicKey, authority.publicKey);

      // Fund user with USDC
      await mintTo(provider, usdcMint.publicKey, userUsdcAccount.publicKey, authority, 10_000_000);
    });

    it("creates a market", async () => {
      // Set close_time far in the future
      const closeTime = new BN(Math.floor(Date.now() / 1000) + 3600);

      await program.methods
        .createMarket(
          marketId,
          closeTime,
          authority.publicKey, // resolver = authority for simplicity
          true,  // can_close_early
          false, // is_parimutuel
          new BN(100), // resolver_fee_bps = 1%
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

      const marketAccount = await program.account.market.fetch(marketPda);
      expect(marketAccount.marketId.toNumber()).to.equal(1);
      expect(marketAccount.authority.toBase58()).to.equal(authority.publicKey.toBase58());
      expect(marketAccount.resolver.toBase58()).to.equal(authority.publicKey.toBase58());
      expect(marketAccount.collateralMint.toBase58()).to.equal(usdcMint.publicKey.toBase58());
      expect(marketAccount.yesMint.toBase58()).to.equal(yesMintPda.toBase58());
      expect(marketAccount.noMint.toBase58()).to.equal(noMintPda.toBase58());
      expect(marketAccount.collateralVault.toBase58()).to.equal(vaultPda.toBase58());
      expect(marketAccount.resolved).to.equal(false);
      expect(marketAccount.canCloseEarly).to.equal(true);
      expect(marketAccount.isParimutuel).to.equal(false);
      expect(marketAccount.resolverFeeBps).to.equal(100);
      expect(marketAccount.collateralLocked.toNumber()).to.equal(0);
      expect(marketAccount.yesSupply.toNumber()).to.equal(0);
      expect(marketAccount.noSupply.toNumber()).to.equal(0);
    });

    it("splits USDC into YES + NO tokens", async () => {
      // Create user YES/NO token accounts (mints are now initialized)
      userYesAccount = await createTokenAccount(provider, yesMintPda, authority.publicKey);
      userNoAccount = await createTokenAccount(provider, noMintPda, authority.publicKey);

      await program.methods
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

      const yesBalance = await getTokenBalance(provider, userYesAccount.publicKey);
      const noBalance = await getTokenBalance(provider, userNoAccount.publicKey);
      expect(yesBalance).to.equal(SPLIT_AMOUNT);
      expect(noBalance).to.equal(SPLIT_AMOUNT);

      const vaultBalance = await getTokenBalance(provider, vaultPda);
      expect(vaultBalance).to.equal(SPLIT_AMOUNT);

      const marketAccount = await program.account.market.fetch(marketPda);
      expect(marketAccount.collateralLocked.toNumber()).to.equal(SPLIT_AMOUNT);
      expect(marketAccount.yesSupply.toNumber()).to.equal(SPLIT_AMOUNT);
      expect(marketAccount.noSupply.toNumber()).to.equal(SPLIT_AMOUNT);
    });

    it("merges YES + NO tokens back into USDC", async () => {
      const mergeAmount = SPLIT_AMOUNT / 2; // Merge half

      await program.methods
        .merge(new BN(mergeAmount))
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

      const remaining = SPLIT_AMOUNT - mergeAmount;
      const yesBalance = await getTokenBalance(provider, userYesAccount.publicKey);
      const noBalance = await getTokenBalance(provider, userNoAccount.publicKey);
      expect(yesBalance).to.equal(remaining);
      expect(noBalance).to.equal(remaining);

      const vaultBalance = await getTokenBalance(provider, vaultPda);
      expect(vaultBalance).to.equal(remaining);

      const marketAccount = await program.account.market.fetch(marketPda);
      expect(marketAccount.collateralLocked.toNumber()).to.equal(remaining);
      expect(marketAccount.yesSupply.toNumber()).to.equal(remaining);
      expect(marketAccount.noSupply.toNumber()).to.equal(remaining);
    });

    it("resolves market with outcome = YES", async () => {
      await program.methods
        .resolve(true) // YES wins
        .accounts({
          resolver: authority.publicKey,
          market: marketPda,
          collateralVault: vaultPda,
          resolverCollateral: resolverUsdcAccount.publicKey,
          tokenProgram: TOKEN_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .rpc();

      const marketAccount = await program.account.market.fetch(marketPda);
      expect(marketAccount.resolved).to.equal(true);
      expect(marketAccount.outcome).to.equal(true);

      // Resolver fee: 1% of remaining collateral
      const remaining = SPLIT_AMOUNT / 2;
      const expectedFee = Math.floor(remaining * 100 / 10000);
      const resolverBalance = await getTokenBalance(provider, resolverUsdcAccount.publicKey);
      expect(resolverBalance).to.equal(expectedFee);

      // collateral_locked should be reduced by fee
      expect(marketAccount.collateralLocked.toNumber()).to.equal(remaining - expectedFee);
    });

    it("claims winning YES tokens for USDC payout", async () => {
      const marketBefore = await program.account.market.fetch(marketPda);
      const yesBefore = await getTokenBalance(provider, userYesAccount.publicKey);
      const usdcBefore = await getTokenBalance(provider, userUsdcAccount.publicKey);

      await program.methods
        .claim()
        .accounts({
          user: authority.publicKey,
          market: marketPda,
          collateralVault: vaultPda,
          userCollateral: userUsdcAccount.publicKey,
          winningMint: yesMintPda,
          userWinning: userYesAccount.publicKey,
          tokenProgram: TOKEN_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .rpc();

      // YES tokens should be burned
      const yesAfter = await getTokenBalance(provider, userYesAccount.publicKey);
      expect(yesAfter).to.equal(0);

      // User should receive USDC payout (non-parimutuel: payout_per_share = PRICE_SCALE, so 1:1)
      const usdcAfter = await getTokenBalance(provider, userUsdcAccount.publicKey);
      expect(usdcAfter).to.be.greaterThan(usdcBefore);

      const marketAfter = await program.account.market.fetch(marketPda);
      expect(marketAfter.yesSupply.toNumber()).to.equal(0);
      expect(marketAfter.collateralLocked.toNumber()).to.equal(0);
    });

    it("closes resolved market", async () => {
      await program.methods
        .closeMarket()
        .accounts({
          authority: authority.publicKey,
          market: marketPda,
          collateralVault: vaultPda,
          yesMint: yesMintPda,
          noMint: noMintPda,
          tokenProgram: TOKEN_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .rpc();

      // Market account should be closed
      const info = await provider.connection.getAccountInfo(marketPda);
      expect(info).to.be.null;
    });
  });

  // ---- Error cases ----

  describe("Error cases", () => {
    it("rejects create_market with close time in the past", async () => {
      const badMarketId = new BN(100);
      const [badMarketPda] = findMarketPda(program.programId, badMarketId);
      const [badYesMint] = findYesMintPda(program.programId, badMarketPda);
      const [badNoMint] = findNoMintPda(program.programId, badMarketPda);
      const [badVault] = findVaultPda(program.programId, badMarketPda);

      const pastTime = new BN(1_000_000); // Way in the past

      try {
        await program.methods
          .createMarket(
            badMarketId,
            pastTime,
            authority.publicKey,
            false,
            false,
            new BN(0),
          )
          .accounts({
            authority: authority.publicKey,
            market: badMarketPda,
            collateralMint: usdcMint.publicKey,
            yesMint: badYesMint,
            noMint: badNoMint,
            collateralVault: badVault,
            tokenProgram: TOKEN_PROGRAM_ID,
            systemProgram: SystemProgram.programId,
          })
          .rpc();
        expect.fail("Should have thrown InvalidCloseTime");
      } catch (err: any) {
        expect(err.toString()).to.contain("InvalidCloseTime");
      }
    });

    it("rejects duplicate market creation", async () => {
      // Create market with id=200
      const dupId = new BN(200);
      const [dupMarketPda] = findMarketPda(program.programId, dupId);
      const [dupYesMint] = findYesMintPda(program.programId, dupMarketPda);
      const [dupNoMint] = findNoMintPda(program.programId, dupMarketPda);
      const [dupVault] = findVaultPda(program.programId, dupMarketPda);

      const closeTime = new BN(Math.floor(Date.now() / 1000) + 7200);

      await program.methods
        .createMarket(
          dupId,
          closeTime,
          authority.publicKey,
          true,
          false,
          new BN(0),
        )
        .accounts({
          authority: authority.publicKey,
          market: dupMarketPda,
          collateralMint: usdcMint.publicKey,
          yesMint: dupYesMint,
          noMint: dupNoMint,
          collateralVault: dupVault,
          tokenProgram: TOKEN_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .rpc();

      // Attempt to create the same market again
      try {
        await program.methods
          .createMarket(
            dupId,
            closeTime,
            authority.publicKey,
            true,
            false,
            new BN(0),
          )
          .accounts({
            authority: authority.publicKey,
            market: dupMarketPda,
            collateralMint: usdcMint.publicKey,
            yesMint: dupYesMint,
            noMint: dupNoMint,
            collateralVault: dupVault,
            tokenProgram: TOKEN_PROGRAM_ID,
            systemProgram: SystemProgram.programId,
          })
          .rpc();
        expect.fail("Should have thrown on duplicate market");
      } catch (err: any) {
        // Anchor returns a constraint error or "already in use" for duplicate PDA init
        expect(err.toString()).to.match(/already in use|0x0/);
      }
    });

    it("rejects resolve on already resolved market", async () => {
      // Create and resolve a market, then try to resolve again
      const resolvedId = new BN(300);
      const [rMarketPda] = findMarketPda(program.programId, resolvedId);
      const [rYesMint] = findYesMintPda(program.programId, rMarketPda);
      const [rNoMint] = findNoMintPda(program.programId, rMarketPda);
      const [rVault] = findVaultPda(program.programId, rMarketPda);

      const closeTime = new BN(Math.floor(Date.now() / 1000) + 7200);
      const resolverAccount = await createTokenAccount(provider, usdcMint.publicKey, authority.publicKey);

      await program.methods
        .createMarket(
          resolvedId,
          closeTime,
          authority.publicKey,
          true, // can_close_early so we can resolve immediately
          false,
          new BN(0),
        )
        .accounts({
          authority: authority.publicKey,
          market: rMarketPda,
          collateralMint: usdcMint.publicKey,
          yesMint: rYesMint,
          noMint: rNoMint,
          collateralVault: rVault,
          tokenProgram: TOKEN_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .rpc();

      // First resolve succeeds
      await program.methods
        .resolve(true)
        .accounts({
          resolver: authority.publicKey,
          market: rMarketPda,
          collateralVault: rVault,
          resolverCollateral: resolverAccount.publicKey,
          tokenProgram: TOKEN_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .rpc();

      // Second resolve should fail
      try {
        await program.methods
          .resolve(false)
          .accounts({
            resolver: authority.publicKey,
            market: rMarketPda,
            collateralVault: rVault,
            resolverCollateral: resolverAccount.publicKey,
            tokenProgram: TOKEN_PROGRAM_ID,
            systemProgram: SystemProgram.programId,
          })
          .rpc();
        expect.fail("Should have thrown MarketAlreadyResolved");
      } catch (err: any) {
        expect(err.toString()).to.contain("MarketAlreadyResolved");
      }
    });
  });
});
