"""Succeeds if the text is anywhere in the memory of a process. Usage: PID TEXT"""

import sys

pid, text = sys.argv[1], sys.argv[2].encode()
found = []
with open(f"/proc/{pid}/maps") as maps, open(f"/proc/{pid}/mem", "rb", 0) as memory:
    for line in maps:
        area, access, *rest = line.split()
        if "r" not in access or rest[-1].startswith("[v"):
            continue
        start, end = (int(part, 16) for part in area.split("-"))
        try:
            memory.seek(start)
            data = memory.read(end - start)
        except OSError:
            continue
        # Also as JSON has it.
        for form in (text, text.replace(b"\\", b"\\\\").replace(b'"', b'\\"')):
            if form in data:
                found.append(rest[-1] if len(rest) > 3 else "heap")
if found:
    print("found in", *set(found))
sys.exit(not found)
