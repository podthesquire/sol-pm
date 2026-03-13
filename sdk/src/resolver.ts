import { PublicKey, TransactionInstruction, SystemProgram } from "@solana/web3.js";
import { TOKEN_PROGRAM_ID } from "@solana/spl-token";
import BN from "bn.js";
import { PM_CORE_PROGRAM_ID } from "./core";

export const PM_RESOLVER_PROGRAM_ID = new PublicKey(
  "4FruEU3tx21AAvYNFjnChidJ2TqmJeumsWjxTEsJYFDt"
);

// --- Anchor discriminators (first 8 bytes of sha256("global:<method_name>")) ---

const DISC_REGISTER_CONDITION = Buffer.from([
  0x7b, 0xa2, 0xe1, 0x0d, 0x53, 0x94, 0xf8, 0x67,
]);
const DISC_RESOLVE_MARKET = Buffer.from([
  0xd4, 0x15, 0xc9, 0x8e, 0x3a, 0x76, 0x2b, 0xf1,
]);
const DISC_CREATE_PRICE_MARKET = Buffer.from([
  0x88, 0x5c, 0xfd, 0x31, 0xb2, 0xe4, 0x09, 0x7a,
]);

// ---------------------------------------------------------------------------
// Condition type and comparison enums (Borsh-serialized as enum index)
// ---------------------------------------------------------------------------

export enum ConditionType {
  PriceFeed = 0,
  Ratio = 1,
  Authority = 2,
}

export enum Comparison {
  Lt = 0,
  Gt = 1,
  Lte = 2,
  Gte = 3,
  Eq = 4,
  Neq = 5,
}

// ---------------------------------------------------------------------------
// PDA helpers
// ---------------------------------------------------------------------------

export function findConditionPda(
  market: PublicKey,
  programId: PublicKey = PM_RESOLVER_PROGRAM_ID
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("condition"), market.toBuffer()],
    programId
  );
}

export function findSolFactoryPda(
  programId: PublicKey = PM_RESOLVER_PROGRAM_ID
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("sol_factory")],
    programId
  );
}

// ---------------------------------------------------------------------------
// Instruction builders
// ---------------------------------------------------------------------------

export function registerCondition(
  authority: PublicKey,
  market: PublicKey,
  conditionType: ConditionType,
  oracleFeedA: PublicKey | null,
  oracleFeedB: PublicKey | null,
  threshold: BN,
  comparison: Comparison,
  programId: PublicKey = PM_RESOLVER_PROGRAM_ID
): TransactionInstruction {
  const [condition] = findConditionPda(market, programId);

  // Serialize: disc(8) + condition_type(1) + option<pubkey>(1+32) + option<pubkey>(1+32) + threshold(8) + comparison(1)
  const data = Buffer.alloc(8 + 1 + 33 + 33 + 8 + 1);
  let offset = 0;
  DISC_REGISTER_CONDITION.copy(data, offset);
  offset += 8;
  data.writeUInt8(conditionType, offset);
  offset += 1;

  // Option<Pubkey> for feed A
  if (oracleFeedA) {
    data.writeUInt8(1, offset);
    offset += 1;
    oracleFeedA.toBuffer().copy(data, offset);
    offset += 32;
  } else {
    data.writeUInt8(0, offset);
    offset += 33;
  }

  // Option<Pubkey> for feed B
  if (oracleFeedB) {
    data.writeUInt8(1, offset);
    offset += 1;
    oracleFeedB.toBuffer().copy(data, offset);
    offset += 32;
  } else {
    data.writeUInt8(0, offset);
    offset += 33;
  }

  data.writeBigInt64LE(BigInt(threshold.toString()), offset);
  offset += 8;
  data.writeUInt8(comparison, offset);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: authority, isSigner: true, isWritable: true },
      { pubkey: market, isSigner: false, isWritable: false },
      { pubkey: condition, isSigner: false, isWritable: true },
      { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function resolveMarket(
  authority: PublicKey,
  market: PublicKey,
  collateralVault: PublicKey,
  resolverCollateral: PublicKey,
  outcome: boolean,
  oracleAccount?: PublicKey,
  programId: PublicKey = PM_RESOLVER_PROGRAM_ID
): TransactionInstruction {
  const [condition] = findConditionPda(market, programId);

  const data = Buffer.alloc(8 + 1);
  DISC_RESOLVE_MARKET.copy(data, 0);
  data.writeUInt8(outcome ? 1 : 0, 8);

  const keys = [
    { pubkey: authority, isSigner: true, isWritable: true },
    { pubkey: market, isSigner: false, isWritable: true },
    { pubkey: condition, isSigner: false, isWritable: true },
    { pubkey: collateralVault, isSigner: false, isWritable: true },
    { pubkey: resolverCollateral, isSigner: false, isWritable: true },
    { pubkey: PM_CORE_PROGRAM_ID, isSigner: false, isWritable: false },
    { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
    { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
  ];

  // Optional oracle account for PriceFeed/Ratio conditions
  if (oracleAccount) {
    keys.push({
      pubkey: oracleAccount,
      isSigner: false,
      isWritable: false,
    });
  }

  return new TransactionInstruction({
    programId,
    keys,
    data,
  });
}

export function createPriceMarket(
  authority: PublicKey,
  marketId: BN,
  closeTime: BN,
  resolverFeeBps: number,
  collateralMint: PublicKey,
  oracleFeed: PublicKey,
  threshold: BN,
  comparison: Comparison,
  programId: PublicKey = PM_RESOLVER_PROGRAM_ID
): TransactionInstruction {
  // Derive core PDAs
  const marketIdBuf = marketId.toArrayLike(Buffer, "le", 8);
  const [market] = PublicKey.findProgramAddressSync(
    [Buffer.from("market"), marketIdBuf],
    PM_CORE_PROGRAM_ID
  );
  const [yesMint] = PublicKey.findProgramAddressSync(
    [Buffer.from("yes_mint"), market.toBuffer()],
    PM_CORE_PROGRAM_ID
  );
  const [noMint] = PublicKey.findProgramAddressSync(
    [Buffer.from("no_mint"), market.toBuffer()],
    PM_CORE_PROGRAM_ID
  );
  const [collateralVault] = PublicKey.findProgramAddressSync(
    [Buffer.from("vault"), market.toBuffer()],
    PM_CORE_PROGRAM_ID
  );
  const [condition] = findConditionPda(market, programId);

  // Serialize: disc(8) + market_id(8) + close_time(8) + resolver_fee_bps(2) + feed(32) + threshold(8) + comparison(1)
  const data = Buffer.alloc(8 + 8 + 8 + 2 + 32 + 8 + 1);
  let offset = 0;
  DISC_CREATE_PRICE_MARKET.copy(data, offset);
  offset += 8;
  data.writeBigUInt64LE(BigInt(marketId.toString()), offset);
  offset += 8;
  data.writeBigInt64LE(BigInt(closeTime.toString()), offset);
  offset += 8;
  data.writeUInt16LE(resolverFeeBps, offset);
  offset += 2;
  oracleFeed.toBuffer().copy(data, offset);
  offset += 32;
  data.writeBigInt64LE(BigInt(threshold.toString()), offset);
  offset += 8;
  data.writeUInt8(comparison, offset);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: authority, isSigner: true, isWritable: true },
      { pubkey: market, isSigner: false, isWritable: true },
      { pubkey: collateralMint, isSigner: false, isWritable: false },
      { pubkey: yesMint, isSigner: false, isWritable: true },
      { pubkey: noMint, isSigner: false, isWritable: true },
      { pubkey: collateralVault, isSigner: false, isWritable: true },
      { pubkey: condition, isSigner: false, isWritable: true },
      { pubkey: PM_CORE_PROGRAM_ID, isSigner: false, isWritable: false },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
      { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
    ],
    data,
  });
}
