// CLI runner used by the cross-library benchmark in ../README.md.
//
// Reads the chat export once and loops parseString `iters` times so that Node
// process startup is negligible under hyperfine. No stdout output
// (a one-line summary on stderr) to keep wall-clock measurements clean.

import { parseString } from 'whatsapp-chat-parser';
import { readFileSync } from 'node:fs';

const [, , path, itersStr, variant] = process.argv;
if (!path || !itersStr || !variant) {
    console.error('usage: node runner.mjs <path> <iters> <variant>');
    console.error('  variants: default | days_first | days_first_attach');
    process.exit(2);
}
const iters = Number(itersStr);

const content = readFileSync(path, 'utf8');

function opts() {
    switch (variant) {
        case 'default': return undefined;
        case 'days_first': return { daysFirst: true };
        case 'days_first_attach': return { daysFirst: true, parseAttachments: true };
        default: throw new Error(`unknown variant: ${variant}`);
    }
}

let totalMsgs = 0;
// Sink via a global to defeat dead-code elimination.
globalThis.__sink = null;
for (let i = 0; i < iters; i++) {
    const msgs = parseString(content, opts());
    totalMsgs += msgs.length;
    globalThis.__sink = msgs;
}
console.error(`iters=${iters} total_msgs=${totalMsgs}`);
