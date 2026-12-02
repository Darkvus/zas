# Script commands

A command is a folder with a `command.toml` and a script. Zas reads the folders in
`%APPDATA%\Zas\commands` every time it opens (tray menu: *Commands folder*). Copy one
of the folders in [`examples/commands`](../examples/commands) to start.

```
%APPDATA%\Zas\commands\
  hello\
    command.toml
    main.py
```

Type the keyword, a space, then the query: `hello some words`. Typing only the
keyword does nothing, so `pr` still finds *Printers* while `pr ` addresses a command
whose keyword is `pr`.

## command.toml

```toml
name = "Hello"            # optional, defaults to the folder name
keyword = "hello"         # one word, no accents or case
description = "Echoes"    # optional, shown by commands in "run" mode
mode = "filter"           # "filter" (default) or "run"
runtime = "windows"       # "windows" (default), "wsl" or "wsl:<distribution>"
run = "main.py"           # the script, a path inside this folder
command = ["python"]      # optional: the program that reads the script
```

Unknown keys are an error, so a typo does not go unnoticed. A folder that cannot be
used shows up when you type its name, with the reason.

### Which program runs the script

Unless `command` says otherwise, by extension:

| Extension | `windows` | `wsl` |
|-----------|-----------|-------|
| `.py` | `python` | `python3` |
| `.ps1` | `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File` | n/a |
| `.bat` `.cmd` `.exe` `.com` | run directly | n/a |
| `.sh` `.bash` | `bash` | `bash` |
| `.js` `.mjs` `.cjs` | `node` | `node` |
| `.ts` | `bun` | `bun` |
| `.vbs` | `cscript.exe //Nologo` | n/a |
| `.rb` `.pl` `.php` | `ruby` `perl` `php` | same |
| none | n/a | run directly (needs a shebang line) |

Anything else: list the program in `command`, for example
`command = ["deno", "run", "-A"]`. Use a full path if the program is not on `PATH`.
In WSL, programs are started without a shell, so tools that a login shell would put
on `PATH` (nvm, for example) need their full path.

## The process

- The query is **one argument**, after the script: `python main.py "some words"`. It
  is empty (`""`) right after the keyword. Nothing the user types is ever parsed by a
  shell or placed in a command line string.
- The working folder is the command folder.
- A script that takes more than **2 seconds**, prints more than **1 MB** or exits with
  a non-zero code becomes an error result that says why. Pressing `Enter` on it
  copies the details.
- Typing again stops the script that is running, with the programs it started.
  Zas waits for a short pause in the typing before starting one.
- Do not start background programs that keep standard output open.

## Output (mode `filter`)

Print JSON, in UTF-8, to standard output:

```json
{
  "version": 1,
  "items": [
    {
      "title": "Open the latest pull request",
      "subtitle": "my-project",
      "action": { "type": "open_url", "value": "https://example.com" }
    }
  ]
}
```

The order is yours. Zas shows up to 8 results.

| `action.type` | `value` | `Enter` does |
|---------------|---------|--------------|
| `open_url` | an `http` or `https` address | opens it in the default browser |
| `open_path` | a file, a folder or a `\\wsl.localhost\...` path | opens it as Explorer would |
| `copy` | text | copies it to the clipboard |

Any other type, a missing field or any other URL scheme is an error result. The
script cannot make Zas run a program except through `open_path`, which opens a
file the way a double click does.

PowerShell 5 writes the console in the OEM code page: set
`[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)` as the
example does.

## Mode `run`

`mode = "run"` is for commands that do something rather than answer. Typing
`note buy milk` shows one result, the command; `Enter` starts the script with
`buy milk`.

Zas stays open and shows what the script prints, as it prints it: standard output
as normal text and standard error in red, with a line that says it is running and,
when it ends, how (finished, failed with its exit code, or stopped).

- `Esc` stops a command that is still running, with the programs it started; a second
  `Esc` closes Zas. Zas does not close by itself while a command runs.
- There is no time limit, so a command may run as long as it needs. It is stopped if it
  prints more than 1 MB.
- Typing again, once it has ended, goes back to the results.
- Starting another command stops the one that was running.
- Output is read as UTF-8. In a batch file, start with `chcp 65001 >nul`.

To run a command without keeping Zas open, as for a program with a window of its own,
set `show_output = false`: Zas starts it, closes, and does not look at what it prints.

```toml
mode = "run"
show_output = false
```
