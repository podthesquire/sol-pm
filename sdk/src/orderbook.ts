import { PublicKey, TransactionInstruction, SystemProgram } from "@solana/web3.js";
import { TOKEN_PROGRAM_ID } from "@solana/spl-token";
import BN from "bn.js";

export const PM_ORDERBOOK_PROGRAM_ID = new PublicKey(
  "5AtUShLVGuJCEnSaVYWoFV61RAgv39LQCdZ5DemEsoDv"
);

// --- Anchor discriminators (first 8 bytes of sha256("global:<method_name>")) ---

const DISC_CREATE_ASK_POOL = Buffer.from([
  0xa1, 0xc2, 0x3d, 0x5f, 0x18, 0xba, 0x44, 0xc9,
]);
const DISC_CREATE_BID_POOL = Buffer.from([
  0xd3, 0xe7, 0x0a, 0x92, 0x4b, 0x15, 0x67, 0x8e,
]);
const DISC_DEPOSIT = Buffer.from([
  0xf2, 0x23, 0xc6, 0x89, 0x52, 0xe1, 0x31, 0xf6,
]);
const DISC_FILL = Buffer.from([
  0x1a, 0xbc, 0x4d, 0xef, 0x67, 0x89, 0x0a, 0x23,
]);
const DISC_WITHDRAW = Buffer.from([
  0xb7, 0x12, 0xe3, 0x56, 0x2e, 0x07, 0xd0, 0xfa,
]);
const DISC_CLAIM_PROCEEDS = Buffer.from([
  0xc5, 0x94, 0x37, 0xd1, 0xe8, 0xb2, 0x0f, 0x4a,
]);

// ---------------------------------------------------------------------------
// PDA helpers
// ---------------------------------------------------------------------------

export function findOrderPoolPda(
  market: PublicKey,
  side: number, // 0 = ask, 1 = bid
  priceBps: number,
  programId: PublicKey = PM_ORDERBOOK_PROGRAM_ID
): [PublicKey, number] {
  const sideBuf = Buffer.from([side]);
  const priceBuf = Buffer.alloc(2);
  priceBuf.writeUInt16LE(priceBps);
  return PublicKey.findProgramAddressSync(
    [Buffer.from("order_pool"), market.toBuffer(), sideBuf, priceBuf],
    programId
  );
}

export function findPoolVaultPda(
  pool: PublicKey,
  programId: PublicKey = PM_ORDERBOOK_PROGRAM_ID
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("pool_vault"), pool.toBuffer()],
    programId
  );
}

export function findProceedsVaultPda(
  pool: PublicKey,
  programId: PublicKey = PM_ORDERBOOK_PROGRAM_ID
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("proceeds_vault"), pool.toBuffer()],
    programId
  );
}

export function findUserDepositPda(
  pool: PublicKey,
  user: PublicKey,
  programId: PublicKey = PM_ORDERBOOK_PROGRAM_ID
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("user_deposit"), pool.toBuffer(), user.toBuffer()],
    programId
  );
}

// ---------------------------------------------------------------------------
// Instruction builders
// ---------------------------------------------------------------------------

export function createAskPool(
  payer: PublicKey,
  market: PublicKey,
  shareMint: PublicKey,
  proceedsMint: PublicKey,
  priceBps: BN,
  deadline: BN,
  programId: PublicKey = PM_ORDERBOOK_PROGRAM_ID
): TransactionInstruction {
  const [orderPool] = findOrderPoolPda(market, 0, priceBps.toNumber(), programId);
  const [poolVault] = findPoolVaultPda(orderPool, programId);
  const [proceedsVault] = findProceedsVaultPda(orderPool, programId);

  const data = Buffer.alloc(8 + 2 + 8);
  let offset = 0;
  DISC_CREATE_ASK_POOL.copy(data, offset);
  offset += 8;
  data.writeUInt16LE(priceBps.toNumber(), offset);
  offset += 2;
  data.writeBigInt64LE(BigInt(deadline.toString()), offset);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: payer, isSigner: true, isWritable: true },
      { pubkey: market, isSigner: false, isWritable: false },
      { pubkey: shareMint, isSigner: false, isWritable: false },
      { pubkey: orderPool, isSigner: false, isWritable: true },
      { pubkey: poolVault, isSigner: false, isWritable: true },
      { pubkey: proceedsVault, isSigner: false, isWritable: true },
      { pubkey: proceedsMint, isSigner: false, isWritable: false },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
      { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function createBidPool(
  payer: PublicKey,
  market: PublicKey,
  shareMint: PublicKey,
  proceedsMint: PublicKey,
  priceBps: BN,
  deadline: BN,
  programId: PublicKey = PM_ORDERBOOK_PROGRAM_ID
): TransactionInstruction {
  const [orderPool] = findOrderPoolPda(market, 1, priceBps.toNumber(), programId);
  const [poolVault] = findPoolVaultPda(orderPool, programId);
  const [proceedsVault] = findProceedsVaultPda(orderPool, programId);

  const data = Buffer.alloc(8 + 2 + 8);
  let offset = 0;
  DISC_CREATE_BID_POOL.copy(data, offset);
  offset += 8;
  data.writeUInt16LE(priceBps.toNumber(), offset);
  offset += 2;
  data.writeBigInt64LE(BigInt(deadline.toString()), offset);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: payer, isSigner: true, isWritable: true },
      { pubkey: market, isSigner: false, isWritable: false },
      { pubkey: shareMint, isSigner: false, isWritable: false },
      { pubkey: orderPool, isSigner: false, isWritable: true },
      { pubkey: poolVault, isSigner: false, isWritable: true },
      { pubkey: proceedsVault, isSigner: false, isWritable: true },
      { pubkey: proceedsMint, isSigner: false, isWritable: false },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
      { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function deposit(
  user: PublicKey,
  orderPool: PublicKey,
  poolVault: PublicKey,
  userTokenAccount: PublicKey,
  amount: BN,
  programId: PublicKey = PM_ORDERBOOK_PROGRAM_ID
): TransactionInstruction {
  const [userDeposit] = findUserDepositPda(orderPool, user, programId);

  const data = Buffer.alloc(8 + 8);
  DISC_DEPOSIT.copy(data, 0);
  data.writeBigUInt64LE(BigInt(amount.toString()), 8);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: user, isSigner: true, isWritable: true },
      { pubkey: orderPool, isSigner: false, isWritable: true },
      { pubkey: poolVault, isSigner: false, isWritable: true },
      { pubkey: userTokenAccount, isSigner: false, isWritable: true },
      { pubkey: userDeposit, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
      { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function fill(
  taker: PublicKey,
  orderPool: PublicKey,
  poolVault: PublicKey,
  proceedsVault: PublicKey,
  takerSendAccount: PublicKey,
  takerReceiveAccount: PublicKey,
  amount: BN,
  programId: PublicKey = PM_ORDERBOOK_PROGRAM_ID
): TransactionInstruction {
  const data = Buffer.alloc(8 + 8);
  DISC_FILL.copy(data, 0);
  data.writeBigUInt64LE(BigInt(amount.toString()), 8);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: taker, isSigner: true, isWritable: true },
      { pubkey: orderPool, isSigner: false, isWritable: true },
      { pubkey: poolVault, isSigner: false, isWritable: true },
      { pubkey: proceedsVault, isSigner: false, isWritable: true },
      { pubkey: takerSendAccount, isSigner: false, isWritable: true },
      { pubkey: takerReceiveAccount, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function withdraw(
  user: PublicKey,
  orderPool: PublicKey,
  poolVault: PublicKey,
  userTokenAccount: PublicKey,
  amount: BN,
  programId: PublicKey = PM_ORDERBOOK_PROGRAM_ID
): TransactionInstruction {
  const [userDeposit] = findUserDepositPda(orderPool, user, programId);

  const data = Buffer.alloc(8 + 8);
  DISC_WITHDRAW.copy(data, 0);
  data.writeBigUInt64LE(BigInt(amount.toString()), 8);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: user, isSigner: true, isWritable: true },
      { pubkey: orderPool, isSigner: false, isWritable: true },
      { pubkey: poolVault, isSigner: false, isWritable: true },
      { pubkey: userTokenAccount, isSigner: false, isWritable: true },
      { pubkey: userDeposit, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function claimProceeds(
  user: PublicKey,
  orderPool: PublicKey,
  proceedsVault: PublicKey,
  userTokenAccount: PublicKey,
  programId: PublicKey = PM_ORDERBOOK_PROGRAM_ID
): TransactionInstruction {
  const [userDeposit] = findUserDepositPda(orderPool, user, programId);

  const data = Buffer.from(DISC_CLAIM_PROCEEDS);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: user, isSigner: true, isWritable: true },
      { pubkey: orderPool, isSigner: false, isWritable: true },
      { pubkey: proceedsVault, isSigner: false, isWritable: true },
      { pubkey: userTokenAccount, isSigner: false, isWritable: true },
      { pubkey: userDeposit, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
    ],
    data,
  });
}
