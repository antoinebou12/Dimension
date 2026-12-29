// Several copies of this repository can run the tests at the same time, for example git worktrees.
// So each folder has its own port, and a page that only the server of this folder has.

const { createHash } = require("node:crypto");
const { realpathSync } = require("node:fs");
const { join } = require("node:path");

const name = createHash("sha256").update(realpathSync.native(join(__dirname, ".."))).digest();

/** From 20000 to 29999. Systems do not hand out these ports by themselves. */
exports.PORT = 20_000 + (name.readUInt32BE() % 10_000);
/** Address of the page. Servers of other folders do not find it. */
exports.SIGN = `/served-from/${name.toString("hex", 0, 8)}`;
