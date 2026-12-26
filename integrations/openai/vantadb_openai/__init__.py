from importlib.metadata import PackageNotFoundError
from importlib.metadata import version as _version

from vantadb_openai.vectorstore import VantaDBOpenAI

try:
    __version__ = _version("vantadb-openai-adapter")
except PackageNotFoundError:
    __version__ = "0.0.0"

__all__ = ["VantaDBOpenAI", "__version__"]
