import { PublicKey, TransactionInstruction, SystemProgram } from "@solana/web3.js";
import { TOKEN_PROGRAM_ID } from "@solana/spl-token";
import BN from "bn.js";

export const PM_AMM_PROGRAM_ID = new PublicKey(
  "6zmapSbzauK9tMi9X47DQLYPLUhyHREXHaqeerMGCp37"
);

// --- Anchor discriminators (first 8 bytes of sha256("global:<method_name>")) ---

const DISC_CREATE_POOL = Buffer.from([
  0xe9, 0x92, 0xd1, 0x8e, 0xcd, 0xf0, 0xf8, 0x05,
]);
const DISC_ADD_LIQUIDITY = Buffer.from([
  0xb6, 0x41, 0xb4, 0x3a, 0xd9, 0xbc, 0x2b, 0x6e,
]);
const DISC_REMOVE_LIQUIDITY = Buffer.from([
  0x80, 0x19, 0x53, 0x3d, 0x9d, 0x7e, 0x93, 0x43,
]);
const DISC_SWAP_EXACT_IN = Buffer.from([
  0xe0, 0x3b, 0x96, 0x2c, 0x07, 0x1d, 0x70, 0xeb,
]);
const DISC_SWAP_EXACT_OUT = Buffer.from([
  0x5b, 0x6b, 0x7d, 0x88, 0xe5, 0x6e, 0x3b, 0x14,
]);

// ---------------------------------------------------------------------------
// PDA helpers
// ---------------------------------------------------------------------------

export function findPoolPda(
  market: PublicKey,
  programId: PublicKey = PM_AMM_PROGRAM_ID
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("pool"), market.toBuffer()],
    programId
  );
}

export function findPoolYesVaultPda(
  pool: PublicKey,
  programId: PublicKey = PM_AMM_PROGRAM_ID
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("pool_yes"), pool.toBuffer()],
    programId
  );
}

export function findPoolNoVaultPda(
  pool: PublicKey,
  programId: PublicKey = PM_AMM_PROGRAM_ID
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("pool_no"), pool.toBuffer()],
    programId
  );
}

export function findLpMintPda(
  pool: PublicKey,
  programId: PublicKey = PM_AMM_PROGRAM_ID
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("lp_mint"), pool.toBuffer()],
    programId
  );
}

export function findObservationBufferPda(
  pool: PublicKey,
  programId: PublicKey = PM_AMM_PROGRAM_ID
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("observations"), pool.toBuffer()],
    programId
  );
}

export function findPriceHistoryBufferPda(
  pool: PublicKey,
  programId: PublicKey = PM_AMM_PROGRAM_ID
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("price_history"), pool.toBuffer()],
    programId
  );
}

// ---------------------------------------------------------------------------
// Fee config type
// ---------------------------------------------------------------------------

export interface FeeConfig {
  maxFeeBps: number;
  minFeeBps: number;
  bootstrapWindow: number;
  maxSkewFeeBps: number;
  maxPriceImpactBps: number;
  maxVolatilityFeeBps: number;
  feeCapBps: number;
}

function serializeFeeConfig(config: FeeConfig): Buffer {
  const buf = Buffer.alloc(16);
  buf.writeUInt16LE(config.maxFeeBps, 0);
  buf.writeUInt16LE(config.minFeeBps, 2);
  buf.writeInt32LE(config.bootstrapWindow, 4);
  buf.writeUInt16LE(config.maxSkewFeeBps, 8);
  buf.writeUInt16LE(config.maxPriceImpactBps, 10);
  buf.writeUInt16LE(config.maxVolatilityFeeBps, 12);
  buf.writeUInt16LE(config.feeCapBps, 14);
  return buf;
}

// ---------------------------------------------------------------------------
// Instruction builders
// ---------------------------------------------------------------------------

export function createPool(
  payer: PublicKey,
  market: PublicKey,
  yesMint: PublicKey,
  noMint: PublicKey,
  feeConfig: FeeConfig,
  programId: PublicKey = PM_AMM_PROGRAM_ID
): TransactionInstruction {
  const [pool] = findPoolPda(market, programId);
  const [yesVault] = findPoolYesVaultPda(pool, programId);
  const [noVault] = findPoolNoVaultPda(pool, programId);
  const [lpMint] = findLpMintPda(pool, programId);
  const [observationBuffer] = findObservationBufferPda(pool, programId);
  const [priceHistoryBuffer] = findPriceHistoryBufferPda(pool, programId);

  const feeData = serializeFeeConfig(feeConfig);
  const data = Buffer.alloc(8 + feeData.length);
  DISC_CREATE_POOL.copy(data, 0);
  feeData.copy(data, 8);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: payer, isSigner: true, isWritable: true },
      { pubkey: market, isSigner: false, isWritable: false },
      { pubkey: yesMint, isSigner: false, isWritable: false },
      { pubkey: noMint, isSigner: false, isWritable: false },
      { pubkey: pool, isSigner: false, isWritable: true },
      { pubkey: yesVault, isSigner: false, isWritable: true },
      { pubkey: noVault, isSigner: false, isWritable: true },
      { pubkey: lpMint, isSigner: false, isWritable: true },
      { pubkey: observationBuffer, isSigner: false, isWritable: true },
      { pubkey: priceHistoryBuffer, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
      { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function addLiquidity(
  user: PublicKey,
  pool: PublicKey,
  yesMint: PublicKey,
  noMint: PublicKey,
  lpMint: PublicKey,
  yesVault: PublicKey,
  noVault: PublicKey,
  userYes: PublicKey,
  userNo: PublicKey,
  userLp: PublicKey,
  yesAmount: BN,
  noAmount: BN,
  minLpTokens: BN,
  programId: PublicKey = PM_AMM_PROGRAM_ID
): TransactionInstruction {
  const data = Buffer.alloc(8 + 8 + 8 + 8);
  let offset = 0;
  DISC_ADD_LIQUIDITY.copy(data, offset);
  offset += 8;
  data.writeBigUInt64LE(BigInt(yesAmount.toString()), offset);
  offset += 8;
  data.writeBigUInt64LE(BigInt(noAmount.toString()), offset);
  offset += 8;
  data.writeBigUInt64LE(BigInt(minLpTokens.toString()), offset);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: user, isSigner: true, isWritable: true },
      { pubkey: pool, isSigner: false, isWritable: true },
      { pubkey: yesMint, isSigner: false, isWritable: false },
      { pubkey: noMint, isSigner: false, isWritable: false },
      { pubkey: lpMint, isSigner: false, isWritable: true },
      { pubkey: yesVault, isSigner: false, isWritable: true },
      { pubkey: noVault, isSigner: false, isWritable: true },
      { pubkey: userYes, isSigner: false, isWritable: true },
      { pubkey: userNo, isSigner: false, isWritable: true },
      { pubkey: userLp, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function removeLiquidity(
  user: PublicKey,
  pool: PublicKey,
  yesMint: PublicKey,
  noMint: PublicKey,
  lpMint: PublicKey,
  yesVault: PublicKey,
  noVault: PublicKey,
  userYes: PublicKey,
  userNo: PublicKey,
  userLp: PublicKey,
  lpAmount: BN,
  minYes: BN,
  minNo: BN,
  programId: PublicKey = PM_AMM_PROGRAM_ID
): TransactionInstruction {
  const data = Buffer.alloc(8 + 8 + 8 + 8);
  let offset = 0;
  DISC_REMOVE_LIQUIDITY.copy(data, offset);
  offset += 8;
  data.writeBigUInt64LE(BigInt(lpAmount.toString()), offset);
  offset += 8;
  data.writeBigUInt64LE(BigInt(minYes.toString()), offset);
  offset += 8;
  data.writeBigUInt64LE(BigInt(minNo.toString()), offset);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: user, isSigner: true, isWritable: true },
      { pubkey: pool, isSigner: false, isWritable: true },
      { pubkey: yesMint, isSigner: false, isWritable: false },
      { pubkey: noMint, isSigner: false, isWritable: false },
      { pubkey: lpMint, isSigner: false, isWritable: true },
      { pubkey: yesVault, isSigner: false, isWritable: true },
      { pubkey: noVault, isSigner: false, isWritable: true },
      { pubkey: userYes, isSigner: false, isWritable: true },
      { pubkey: userNo, isSigner: false, isWritable: true },
      { pubkey: userLp, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function swapExactIn(
  user: PublicKey,
  pool: PublicKey,
  yesVault: PublicKey,
  noVault: PublicKey,
  userYes: PublicKey,
  userNo: PublicKey,
  priceHistoryBuffer: PublicKey,
  observationBuffer: PublicKey,
  amountIn: BN,
  minOut: BN,
  yesToNo: boolean,
  programId: PublicKey = PM_AMM_PROGRAM_ID
): TransactionInstruction {
  const data = Buffer.alloc(8 + 8 + 8 + 1);
  let offset = 0;
  DISC_SWAP_EXACT_IN.copy(data, offset);
  offset += 8;
  data.writeBigUInt64LE(BigInt(amountIn.toString()), offset);
  offset += 8;
  data.writeBigUInt64LE(BigInt(minOut.toString()), offset);
  offset += 8;
  data.writeUInt8(yesToNo ? 1 : 0, offset);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: user, isSigner: true, isWritable: true },
      { pubkey: pool, isSigner: false, isWritable: true },
      { pubkey: yesVault, isSigner: false, isWritable: true },
      { pubkey: noVault, isSigner: false, isWritable: true },
      { pubkey: userYes, isSigner: false, isWritable: true },
      { pubkey: userNo, isSigner: false, isWritable: true },
      { pubkey: priceHistoryBuffer, isSigner: false, isWritable: true },
      { pubkey: observationBuffer, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function swapExactOut(
  user: PublicKey,
  pool: PublicKey,
  yesVault: PublicKey,
  noVault: PublicKey,
  userYes: PublicKey,
  userNo: PublicKey,
  priceHistoryBuffer: PublicKey,
  observationBuffer: PublicKey,
  amountOut: BN,
  maxIn: BN,
  yesToNo: boolean,
  programId: PublicKey = PM_AMM_PROGRAM_ID
): TransactionInstruction {
  const data = Buffer.alloc(8 + 8 + 8 + 1);
  let offset = 0;
  DISC_SWAP_EXACT_OUT.copy(data, offset);
  offset += 8;
  data.writeBigUInt64LE(BigInt(amountOut.toString()), offset);
  offset += 8;
  data.writeBigUInt64LE(BigInt(maxIn.toString()), offset);
  offset += 8;
  data.writeUInt8(yesToNo ? 1 : 0, offset);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: user, isSigner: true, isWritable: true },
      { pubkey: pool, isSigner: false, isWritable: true },
      { pubkey: yesVault, isSigner: false, isWritable: true },
      { pubkey: noVault, isSigner: false, isWritable: true },
      { pubkey: userYes, isSigner: false, isWritable: true },
      { pubkey: userNo, isSigner: false, isWritable: true },
      { pubkey: priceHistoryBuffer, isSigner: false, isWritable: true },
      { pubkey: observationBuffer, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
    ],
    data,
  });
}
