"""Discover APFS containers via `diskutil apfs list -plist`."""
import plistlib
from dataclasses import dataclass, field
from typing import List


@dataclass
class Container:
    ref: str                  # e.g. "disk3"
    store: str                # physical store, e.g. "disk0s2"
    capacity: int             # bytes
    free: int                 # bytes
    roles: List[str] = field(default_factory=list)  # union of volume roles

    @property
    def used(self):
        return self.capacity - self.free

    @property
    def is_macos(self):
        return "System" in self.roles and "Data" in self.roles


def parse_apfs_list(data: bytes) -> List[Container]:
    root = plistlib.loads(data)
    out = []
    for c in root.get("Containers", []):
        roles = sorted({r for v in c.get("Volumes", []) for r in v.get("Roles", [])})
        out.append(Container(
            ref=c["ContainerReference"],
            store=c.get("DesignatedPhysicalStore", ""),
            capacity=int(c["CapacityCeiling"]),
            free=int(c["CapacityFree"]),
            roles=roles,
        ))
    return out


def discover(runner) -> List[Container]:
    return parse_apfs_list(runner.read(["diskutil", "apfs", "list", "-plist"]))


# A believable 500 GB Apple Silicon Mac, used by --simulate and the tests.
SIMULATED = [
    Container("disk3", "disk0s2", 494_384_795_648, 372_000_000_000,
              ["Data", "Preboot", "Recovery", "System", "VM"]),
]
