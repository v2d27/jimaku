# Makes sure that cmake can be found, which builds the translation engine. Without it on the computer, it goes into
# .tools of this folder, so no administrator is needed. For: source tools/cmake.sh
if ! command -v cmake > /dev/null; then
  if [[ ! -x .tools/bin/cmake ]]; then
    echo "Getting cmake..."
    python3 -m venv .tools
    .tools/bin/pip install --quiet --only-binary=:all: "cmake==4.*"
  fi
  PATH="$PWD/.tools/bin:$PATH"
  export PATH
fi
