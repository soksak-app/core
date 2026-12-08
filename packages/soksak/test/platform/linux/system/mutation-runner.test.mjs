// The cases of the mutation runner that rest on the processes of Linux: process groups, a zombie that no parent reaps, and a
// test child that a signal ends. Windows has no process group of this kind, no zombie and no signal that ends a process.
import assert from "node:assert/strict";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

test("a command group whose last member has ended but is not reaped ends without an error", { timeout: 10000 }, async (t) => {
  const { runBounded } = await import("../../../../scripts/bounded.mjs");
  // The leader starts a holder in another group. The holder starts a member that joins the leader's group and exits; the holder never
  // reaps it, so the member stays a zombie in that group. The leader exits once the process table shows the zombie, and prints the holder.
  const leftover = `
    my $leader = $$;
    pipe(my $read, my $write) or die "pipe: $!";
    my $holder = fork() // die "fork: $!";
    if ($holder == 0) {
      close $read;
      open(STDOUT, ">", "/dev/null"); open(STDERR, ">", "/dev/null");
      setpgrp(0, 0) or die "setpgrp: $!";
      my $member = fork() // die "fork: $!";
      if ($member == 0) { setpgrp(0, $leader) or die "setpgrp: $!"; exit 0; }
      print $write "$member\\n"; close $write;
      sleep;
    }
    close $write;
    my $member = <$read>; chomp $member;
    until (\`ps -o stat= -p $member\` =~ /^Z/) { select(undef, undef, undef, 0.01); }
    print "$holder\\n";`;
  let holder = "";
  t.after(() => { if (/^\d+\n$/.test(holder)) process.kill(Number(holder), "SIGKILL"); });
  const result = await runBounded("perl", ["-e", leftover], { timeout: 5000, stdout: "pipe",
    onSpawn: (child) => child.stdout.on("data", (chunk) => { holder += chunk; }) });
  assert.match(holder, /^\d+\n$/, "the leader did not report its holder");
  assert.deepEqual({ reason: result.reason, code: result.code, error: result.error }, { reason: "exit", code: 0, error: null });
});

test("mutation execution classifies a test child that a signal ends as an environment error and retains its output", { timeout: 10000 }, async (t) => {
  const { runMutationTest } = await import("../../../../scripts/mutation-runner.mjs");
  const directory = await mkdtemp(join(tmpdir(), "soksak-mutation-test-"));
  t.after(() => rm(directory, { recursive: true, force: true }));
  await writeFile(join(directory, "case.test.mjs"), 'process.kill(process.pid, "SIGTERM");');
  const result = await runMutationTest({ root: directory, file: "case.test.mjs", timeout: 5000, evidence: join(directory, "evidence") });
  assert.equal(result.classification, "environment-error", JSON.stringify(result));
  assert.ok((await readFile(result.stdout, "utf8")).length > 0);
  assert.equal(typeof await readFile(result.stderr, "utf8"), "string");
  const record = JSON.parse(await readFile(result.record, "utf8"));
  assert.equal(record.classification, "environment-error");
  assert.equal(record.code, result.code);
});
