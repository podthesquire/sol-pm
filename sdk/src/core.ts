import { PublicKey, TransactionInstruction, SystemProgram } from "@solana/web3.js";
import { TOKEN_PROGRAM_ID } from "@solana/spl-token";
import BN from "bn.js";

export const PM_CORE_PROGRAM_ID = new PublicKey(
  "9dikrEFTsLTAHT9ncHZbhwtAfwyWeJtNULtnph1xFABc"
);

// --- Anchor discriminators (first 8 bytes of sha256("global:<method_name>")) ---

const DISC_CREATE_MARKET = Buffer.from([
  0x67, 0xe2, 0x61, 0xeb, 0xc8, 0xbc, 0xfb, 0xfe,
]);
const DISC_SPLIT = Buffer.from([
  0x7c, 0xbd, 0x1b, 0x2b, 0xd8, 0x28, 0x93, 0x42,
]);
const DISC_MERGE = Buffer.from([
  0x94, 0x8d, 0xec, 0x2f, 0xae, 0x7e, 0x45, 0x6f,
]);
const DISC_RESOLVE = Buffer.from([
  0xf6, 0x96, 0xec, 0xce, 0x6c, 0x3f, 0x3a, 0x0a,
]);
const DISC_CLAIM = Buffer.from([
  0x3e, 0xc6, 0xd6, 0xc1, 0xd8, 0x21, 0xd6, 0x20,
]);
const DISC_CLOSE_MARKET = Buffer.from([
  0x6c, 0x29, 0xe3, 0x1e, 0x34, 0x42, 0xe7, 0x0c,
]);

// ---------------------------------------------------------------------------
// PDA helpers
// ---------------------------------------------------------------------------

export function findMarketPda(
  marketId: BN,
  programId: PublicKey = PM_CORE_PROGRAM_ID
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("market"), marketId.toArrayLike(Buffer, "le", 8)],
    programId
  );
}

export function findYesMintPda(
  market: PublicKey,
  programId: PublicKey = PM_CORE_PROGRAM_ID
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("yes_mint"), market.toBuffer()],
    programId
  );
}

export function findNoMintPda(
  market: PublicKey,
  programId: PublicKey = PM_CORE_PROGRAM_ID
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("no_mint"), market.toBuffer()],
    programId
  );
}

export function findVaultPda(
  market: PublicKey,
  programId: PublicKey = PM_CORE_PROGRAM_ID
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("vault"), market.toBuffer()],
    programId
  );
}

// ---------------------------------------------------------------------------
// Instruction builders
// ---------------------------------------------------------------------------

export function createMarket(
  authority: PublicKey,
  marketId: BN,
  closeTime: BN,
  resolver: PublicKey,
  canCloseEarly: boolean,
  isParimutuel: boolean,
  resolverFeeBps: number,
  collateralMint: PublicKey,
  programId: PublicKey = PM_CORE_PROGRAM_ID
): TransactionInstruction {
  const [market] = findMarketPda(marketId, programId);
  const [yesMint] = findYesMintPda(market, programId);
  const [noMint] = findNoMintPda(market, programId);
  const [collateralVault] = findVaultPda(market, programId);

  const data = Buffer.alloc(8 + 8 + 8 + 32 + 1 + 1 + 2);
  let offset = 0;
  DISC_CREATE_MARKET.copy(data, offset);
  offset += 8;
  data.writeBigUInt64LE(BigInt(marketId.toString()), offset);
  offset += 8;
  data.writeBigInt64LE(BigInt(closeTime.toString()), offset);
  offset += 8;
  resolver.toBuffer().copy(data, offset);
  offset += 32;
  data.writeUInt8(canCloseEarly ? 1 : 0, offset);
  offset += 1;
  data.writeUInt8(isParimutuel ? 1 : 0, offset);
  offset += 1;
  data.writeUInt16LE(resolverFeeBps, offset);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: authority, isSigner: true, isWritable: true },
      { pubkey: market, isSigner: false, isWritable: true },
      { pubkey: collateralMint, isSigner: false, isWritable: false },
      { pubkey: yesMint, isSigner: false, isWritable: true },
      { pubkey: noMint, isSigner: false, isWritable: true },
      { pubkey: collateralVault, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
      { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function split(
  user: PublicKey,
  market: PublicKey,
  collateralVault: PublicKey,
  userCollateral: PublicKey,
  yesMint: PublicKey,
  noMint: PublicKey,
  userYes: PublicKey,
  userNo: PublicKey,
  amount: BN,
  programId: PublicKey = PM_CORE_PROGRAM_ID
): TransactionInstruction {
  const data = Buffer.alloc(8 + 8);
  DISC_SPLIT.copy(data, 0);
  data.writeBigUInt64LE(BigInt(amount.toString()), 8);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: user, isSigner: true, isWritable: true },
      { pubkey: market, isSigner: false, isWritable: true },
      { pubkey: collateralVault, isSigner: false, isWritable: true },
      { pubkey: userCollateral, isSigner: false, isWritable: true },
      { pubkey: yesMint, isSigner: false, isWritable: true },
      { pubkey: noMint, isSigner: false, isWritable: true },
      { pubkey: userYes, isSigner: false, isWritable: true },
      { pubkey: userNo, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function merge(
  user: PublicKey,
  market: PublicKey,
  collateralVault: PublicKey,
  userCollateral: PublicKey,
  yesMint: PublicKey,
  noMint: PublicKey,
  userYes: PublicKey,
  userNo: PublicKey,
  amount: BN,
  programId: PublicKey = PM_CORE_PROGRAM_ID
): TransactionInstruction {
  const data = Buffer.alloc(8 + 8);
  DISC_MERGE.copy(data, 0);
  data.writeBigUInt64LE(BigInt(amount.toString()), 8);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: user, isSigner: true, isWritable: true },
      { pubkey: market, isSigner: false, isWritable: true },
      { pubkey: collateralVault, isSigner: false, isWritable: true },
      { pubkey: userCollateral, isSigner: false, isWritable: true },
      { pubkey: yesMint, isSigner: false, isWritable: true },
      { pubkey: noMint, isSigner: false, isWritable: true },
      { pubkey: userYes, isSigner: false, isWritable: true },
      { pubkey: userNo, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function resolve(
  resolverAuthority: PublicKey,
  market: PublicKey,
  collateralVault: PublicKey,
  resolverCollateral: PublicKey,
  outcome: boolean,
  programId: PublicKey = PM_CORE_PROGRAM_ID
): TransactionInstruction {
  const data = Buffer.alloc(8 + 1);
  DISC_RESOLVE.copy(data, 0);
  data.writeUInt8(outcome ? 1 : 0, 8);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: resolverAuthority, isSigner: true, isWritable: true },
      { pubkey: market, isSigner: false, isWritable: true },
      { pubkey: collateralVault, isSigner: false, isWritable: true },
      { pubkey: resolverCollateral, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
      { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function claim(
  user: PublicKey,
  market: PublicKey,
  collateralVault: PublicKey,
  userCollateral: PublicKey,
  winningMint: PublicKey,
  userWinning: PublicKey,
  programId: PublicKey = PM_CORE_PROGRAM_ID
): TransactionInstruction {
  const data = Buffer.from(DISC_CLAIM);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: user, isSigner: true, isWritable: true },
      { pubkey: market, isSigner: false, isWritable: true },
      { pubkey: collateralVault, isSigner: false, isWritable: true },
      { pubkey: userCollateral, isSigner: false, isWritable: true },
      { pubkey: winningMint, isSigner: false, isWritable: true },
      { pubkey: userWinning, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
      { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function closeMarket(
  authority: PublicKey,
  market: PublicKey,
  collateralVault: PublicKey,
  yesMint: PublicKey,
  noMint: PublicKey,
  programId: PublicKey = PM_CORE_PROGRAM_ID
): TransactionInstruction {
  const data = Buffer.from(DISC_CLOSE_MARKET);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: authority, isSigner: true, isWritable: true },
      { pubkey: market, isSigner: false, isWritable: true },
      { pubkey: collateralVault, isSigner: false, isWritable: true },
      { pubkey: yesMint, isSigner: false, isWritable: true },
      { pubkey: noMint, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
      { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
    ],
    data,
  });
}
