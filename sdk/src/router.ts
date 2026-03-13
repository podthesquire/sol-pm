import { PublicKey, TransactionInstruction, SystemProgram } from "@solana/web3.js";
import { TOKEN_PROGRAM_ID } from "@solana/spl-token";
import BN from "bn.js";
import { PM_CORE_PROGRAM_ID } from "./core";

export const PM_ROUTER_PROGRAM_ID = new PublicKey(
  "9jsyndsMRXX5pkLRNhZ7eomDKPMh8fnjADdRmjyWr8fL"
);

// --- Anchor discriminators (first 8 bytes of sha256("global:<method_name>")) ---

const DISC_DEPOSIT_VAULT = Buffer.from([
  0x4e, 0x81, 0x72, 0xa5, 0xd3, 0xf0, 0x9b, 0xc2,
]);
const DISC_WITHDRAW_VAULT = Buffer.from([
  0x96, 0x3a, 0x5e, 0xd7, 0x1b, 0x4c, 0x88, 0xf4,
]);
const DISC_BUY = Buffer.from([
  0x66, 0x06, 0x3d, 0x12, 0x01, 0xda, 0xeb, 0xea,
]);
const DISC_SELL = Buffer.from([
  0x33, 0xe6, 0x85, 0xa4, 0xd0, 0x23, 0x5c, 0x11,
]);
const DISC_REBALANCE = Buffer.from([
  0x0a, 0x47, 0xb5, 0xc8, 0xe2, 0x19, 0x73, 0xd6,
]);
const DISC_CLAIM_REWARDS = Buffer.from([
  0x4f, 0xd7, 0xe0, 0x34, 0xa1, 0x6b, 0x3c, 0x95,
]);

// ---------------------------------------------------------------------------
// PDA helpers
// ---------------------------------------------------------------------------

export function findBootstrapPda(
  market: PublicKey,
  programId: PublicKey = PM_ROUTER_PROGRAM_ID
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("bootstrap"), market.toBuffer()],
    programId
  );
}

export function findVaultPosPda(
  market: PublicKey,
  user: PublicKey,
  programId: PublicKey = PM_ROUTER_PROGRAM_ID
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("vault_pos"), market.toBuffer(), user.toBuffer()],
    programId
  );
}

// ---------------------------------------------------------------------------
// Instruction builders
// ---------------------------------------------------------------------------

export function depositVault(
  user: PublicKey,
  market: PublicKey,
  yesMint: PublicKey,
  noMint: PublicKey,
  userYes: PublicKey,
  userNo: PublicKey,
  yesAmount: BN,
  noAmount: BN,
  programId: PublicKey = PM_ROUTER_PROGRAM_ID
): TransactionInstruction {
  const [bootstrap] = findBootstrapPda(market, programId);
  const [vaultPos] = findVaultPosPda(market, user, programId);

  const data = Buffer.alloc(8 + 8 + 8);
  let offset = 0;
  DISC_DEPOSIT_VAULT.copy(data, offset);
  offset += 8;
  data.writeBigUInt64LE(BigInt(yesAmount.toString()), offset);
  offset += 8;
  data.writeBigUInt64LE(BigInt(noAmount.toString()), offset);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: user, isSigner: true, isWritable: true },
      { pubkey: market, isSigner: false, isWritable: false },
      { pubkey: bootstrap, isSigner: false, isWritable: true },
      { pubkey: vaultPos, isSigner: false, isWritable: true },
      { pubkey: yesMint, isSigner: false, isWritable: false },
      { pubkey: noMint, isSigner: false, isWritable: false },
      { pubkey: userYes, isSigner: false, isWritable: true },
      { pubkey: userNo, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
      { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function withdrawVault(
  user: PublicKey,
  market: PublicKey,
  yesMint: PublicKey,
  noMint: PublicKey,
  userYes: PublicKey,
  userNo: PublicKey,
  lpShares: BN,
  programId: PublicKey = PM_ROUTER_PROGRAM_ID
): TransactionInstruction {
  const [bootstrap] = findBootstrapPda(market, programId);
  const [vaultPos] = findVaultPosPda(market, user, programId);

  const data = Buffer.alloc(8 + 8);
  DISC_WITHDRAW_VAULT.copy(data, 0);
  data.writeBigUInt64LE(BigInt(lpShares.toString()), 8);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: user, isSigner: true, isWritable: true },
      { pubkey: market, isSigner: false, isWritable: false },
      { pubkey: bootstrap, isSigner: false, isWritable: true },
      { pubkey: vaultPos, isSigner: false, isWritable: true },
      { pubkey: yesMint, isSigner: false, isWritable: false },
      { pubkey: noMint, isSigner: false, isWritable: false },
      { pubkey: userYes, isSigner: false, isWritable: true },
      { pubkey: userNo, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function buy(
  user: PublicKey,
  market: PublicKey,
  coreVault: PublicKey,
  yesMint: PublicKey,
  noMint: PublicKey,
  userCollateral: PublicKey,
  userYes: PublicKey,
  userNo: PublicKey,
  amount: BN,
  wantYes: boolean,
  programId: PublicKey = PM_ROUTER_PROGRAM_ID
): TransactionInstruction {
  const [bootstrap] = findBootstrapPda(market, programId);

  const data = Buffer.alloc(8 + 8 + 1);
  let offset = 0;
  DISC_BUY.copy(data, offset);
  offset += 8;
  data.writeBigUInt64LE(BigInt(amount.toString()), offset);
  offset += 8;
  data.writeUInt8(wantYes ? 1 : 0, offset);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: user, isSigner: true, isWritable: true },
      { pubkey: market, isSigner: false, isWritable: true },
      { pubkey: bootstrap, isSigner: false, isWritable: true },
      { pubkey: coreVault, isSigner: false, isWritable: true },
      { pubkey: yesMint, isSigner: false, isWritable: true },
      { pubkey: noMint, isSigner: false, isWritable: true },
      { pubkey: userCollateral, isSigner: false, isWritable: true },
      { pubkey: userYes, isSigner: false, isWritable: true },
      { pubkey: userNo, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
      { pubkey: PM_CORE_PROGRAM_ID, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function sell(
  user: PublicKey,
  market: PublicKey,
  coreVault: PublicKey,
  yesMint: PublicKey,
  noMint: PublicKey,
  userCollateral: PublicKey,
  userYes: PublicKey,
  userNo: PublicKey,
  amount: BN,
  sellingYes: boolean,
  programId: PublicKey = PM_ROUTER_PROGRAM_ID
): TransactionInstruction {
  const [bootstrap] = findBootstrapPda(market, programId);

  const data = Buffer.alloc(8 + 8 + 1);
  let offset = 0;
  DISC_SELL.copy(data, offset);
  offset += 8;
  data.writeBigUInt64LE(BigInt(amount.toString()), offset);
  offset += 8;
  data.writeUInt8(sellingYes ? 1 : 0, offset);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: user, isSigner: true, isWritable: true },
      { pubkey: market, isSigner: false, isWritable: true },
      { pubkey: bootstrap, isSigner: false, isWritable: true },
      { pubkey: coreVault, isSigner: false, isWritable: true },
      { pubkey: yesMint, isSigner: false, isWritable: true },
      { pubkey: noMint, isSigner: false, isWritable: true },
      { pubkey: userCollateral, isSigner: false, isWritable: true },
      { pubkey: userYes, isSigner: false, isWritable: true },
      { pubkey: userNo, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
      { pubkey: PM_CORE_PROGRAM_ID, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function rebalance(
  authority: PublicKey,
  market: PublicKey,
  coreVault: PublicKey,
  yesMint: PublicKey,
  noMint: PublicKey,
  programId: PublicKey = PM_ROUTER_PROGRAM_ID
): TransactionInstruction {
  const [bootstrap] = findBootstrapPda(market, programId);

  const data = Buffer.from(DISC_REBALANCE);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: authority, isSigner: true, isWritable: true },
      { pubkey: market, isSigner: false, isWritable: true },
      { pubkey: bootstrap, isSigner: false, isWritable: true },
      { pubkey: coreVault, isSigner: false, isWritable: true },
      { pubkey: yesMint, isSigner: false, isWritable: true },
      { pubkey: noMint, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
      { pubkey: PM_CORE_PROGRAM_ID, isSigner: false, isWritable: false },
    ],
    data,
  });
}

export function claimRewards(
  user: PublicKey,
  market: PublicKey,
  yesMint: PublicKey,
  noMint: PublicKey,
  userYes: PublicKey,
  userNo: PublicKey,
  programId: PublicKey = PM_ROUTER_PROGRAM_ID
): TransactionInstruction {
  const [bootstrap] = findBootstrapPda(market, programId);
  const [vaultPos] = findVaultPosPda(market, user, programId);

  const data = Buffer.from(DISC_CLAIM_REWARDS);

  return new TransactionInstruction({
    programId,
    keys: [
      { pubkey: user, isSigner: true, isWritable: true },
      { pubkey: market, isSigner: false, isWritable: false },
      { pubkey: bootstrap, isSigner: false, isWritable: true },
      { pubkey: vaultPos, isSigner: false, isWritable: true },
      { pubkey: yesMint, isSigner: false, isWritable: false },
      { pubkey: noMint, isSigner: false, isWritable: false },
      { pubkey: userYes, isSigner: false, isWritable: true },
      { pubkey: userNo, isSigner: false, isWritable: true },
      { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
    ],
    data,
  });
}
