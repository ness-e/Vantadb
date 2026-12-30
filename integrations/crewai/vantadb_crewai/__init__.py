from importlib.metadata import PackageNotFoundError
from importlib.metadata import version as _version

from vantadb_crewai.memory import VantaDBMemoryBackend
from vantadb_crewai.vectorstore import VantaDBTool

try:
    __version__ = _version("vantadb-crewai")
except PackageNotFoundError:
    __version__ = "0.0.0"

__all__ = ["VantaDBMemoryBackend", "VantaDBTool", "__version__"]
