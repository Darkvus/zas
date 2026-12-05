#!/usr/bin/env bash
# Prints the folders of ~/proyectos whose name contains the query.
query="${1:-}"
root="$HOME/proyectos"

# Escapes what JSON does not allow inside a string.
json() { local s=${1//\\/\\\\}; s=${s//\"/\\\"}; printf '%s' "$s"; }

printf '{"version":1,"items":['
first=1
for dir in "$root"/*/; do
  [ -d "$dir" ] || continue
  name=$(basename "$dir")
  # Case-insensitive "contains"; the query is only ever compared, never run.
  [[ "${name,,}" == *"${query,,}"* ]] || continue
  [ $first = 1 ] || printf ','
  first=0
  path="\\\\wsl.localhost\\${WSL_DISTRO_NAME}${dir%/}"
  path=${path//\//\\}
  printf '{"title":"%s","subtitle":"%s","action":{"type":"open_path","value":"%s"}}' \
    "$(json "$name")" "$(json "${dir%/}")" "$(json "$path")"
done
printf ']}'
