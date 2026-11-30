"use strict";
const {createHash} = require("node:crypto");
const {initializeApp} = require("firebase-admin/app");
const {getFirestore, Timestamp} = require("firebase-admin/firestore");
const {onCall, HttpsError} = require("firebase-functions/v2/https");
const {onSchedule} = require("firebase-functions/v2/scheduler");
initializeApp();
const db = getFirestore();
const {newCode} = require("./invite.cjs");
const lifetime = 60 * 60 * 1000;
const fail = (code, message) => { throw new HttpsError(code, message); };
function uid(req) {
  if (!req.auth) fail("unauthenticated", "Sign in first.");
  return req.auth.uid;
}
function room(code) {
  if (typeof code !== "string" || !/^[A-HJ-NP-Z2-9]{8}$/.test(code)) fail("invalid-argument", "Invalid room code.");
  return db.collection("fieldCatchRooms").doc(code);
}
function member(snap, user) {
  const data = snap.data();
  if (!data || data.expires.toMillis() <= Date.now() || ![data.host, data.guest].includes(user))
    fail("permission-denied", "Room unavailable.");
  return data.host === user ? "host" : "guest";
}
function limited(tx, ref, old) {
  const now = Date.now(), recent = old.exists && now - old.get("start") < 60000;
  const count = recent ? old.get("count") + 1 : 1;
  if (count > 12) fail("resource-exhausted", "Try again in one minute.");
  tx.set(ref, {start: recent ? old.get("start") : now, count, expires: Timestamp.fromMillis(now + lifetime)});
}
exports.enter = onCall(async req => {
  const user = uid(req), create = req.data.create === true;
  const ip = createHash("sha256").update(req.rawRequest.ip || user).digest("hex");
  const quota = db.collection("fieldCatchLimits").doc(ip);
  // Commit the quota separately so failed guesses consume attempts too.
  await db.runTransaction(async tx => limited(tx, quota, await tx.get(quota)));
  if (create) {
    for (let attempt=0; attempt<12; attempt++) {
      const code=newCode(req.data.shortInvite === true);
      const created=await db.runTransaction(async tx => {
        const ref=room(code);
        if ((await tx.get(ref)).exists) return false;
        tx.create(ref,{host:user,guest:null,hostSeq:0,guestSeq:0,expires:Timestamp.fromMillis(Date.now()+lifetime)});
        return true;
      });
      if (created) return {code,role:"host"};
    }
    fail("resource-exhausted","Try creating a Field again.");
  }
  const code=req.data.code, ref=room(code);
  return db.runTransaction(async tx => {
    const snap = await tx.get(ref);
    if (!snap.exists || snap.get("expires").toMillis() <= Date.now()) fail("not-found", "Room unavailable.");
    if (snap.get("host") === user) return {code,role:"host"};
    if (snap.get("guest") && snap.get("guest") !== user) fail("already-exists", "Room is full.");
    tx.update(ref,{guest:user});
    return {code,role:"guest"};
  });
});
exports.ice = onCall(async req => {
  const user = uid(req);
  member(await room(req.data.code).get(), user);
  return {iceServers: [{urls: ["stun:stun.l.google.com:19302"]}]};
});
exports.signal = onCall(async req => {
  const user=uid(req), ref=room(req.data.code), {type,body}=req.data;
  if (!["offer","answer","candidate","leave"].includes(type) || typeof body!=="string" || Buffer.byteLength(body)>65536)
    fail("invalid-argument","Invalid signal.");
  return db.runTransaction(async tx=>{
    const snap=await tx.get(ref), role=member(snap,user), key=role+"Seq", seq=snap.get(key)+1;
    if (seq>500) fail("resource-exhausted","Room signaling limit reached.");
    if ((type==="offer" && role!=="host") || (type==="answer" && role!=="guest")) fail("permission-denied","Unexpected role.");
    tx.create(ref.collection(role).doc(String(seq).padStart(4,"0")),{seq,type,body});
    tx.update(ref,{[key]:seq});
    return {seq};
  });
});
exports.poll = onCall(async req=>{
  const user=uid(req),ref=room(req.data.code),snap=await ref.get(), role=member(snap,user);
  const after=req.data.after;
  if(!Number.isSafeInteger(after)||after<0||after>500) fail("invalid-argument","Invalid cursor.");
  const items=await ref.collection(role==="host"?"guest":"host").orderBy("seq").startAfter(after).limit(50).get();
  return {paired:!!snap.get("guest"), signals:items.docs.map(d=>d.data())};
});
exports.expireRooms = onSchedule("every 15 minutes",async()=>{
  for(const name of ["fieldCatchRooms","fieldCatchLimits"]){
    const docs=await db.collection(name).where("expires","<=",Timestamp.now()).limit(200).get();
    for(const doc of docs.docs) await db.recursiveDelete(doc.ref);
  }
});
