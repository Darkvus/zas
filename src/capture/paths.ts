/**
 * The path a WSL distribution sees for a Windows file: `C:\\Users\\a\\x.png` is
 * `/mnt/c/Users/a/x.png`. Other kinds of path have no such name.
 */
export function wslPath(windowsPath: string): string | null {
  const match = /^([A-Za-z]):[\\/](.*)$/.exec(windowsPath);
  if (!match) return null;
  const [, drive = "", rest = ""] = match;
  return `/mnt/${drive.toLowerCase()}/${rest.replaceAll("\\", "/")}`;
}
