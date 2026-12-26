from importlib.metadata import PackageNotFoundError
from importlib.metadata import version as _version

from vantadb_ollama.vectorstore import VantaDBOllama

try:
    __version__ = _version("vantadb-ollama-adapter")
except PackageNotFoundError:
    __version__ = "0.0.0"

__all__ = ["VantaDBOllama", "__version__"]
