"""Parse YAML files. Run with the packages in requirements.txt."""

import sys
from pathlib import Path

import yaml


class UniqueKeyLoader(yaml.SafeLoader):
    """Reject a repeated key, which YAML parsers otherwise accept in silence."""

    def construct_mapping(self, node: yaml.MappingNode, deep: bool = False) -> dict[object, object]:
        keys = [
            self.construct_object(key, deep=True)
            for key, _ in node.value
            if key.tag != "tag:yaml.org,2002:merge"
        ]
        repeated = {key for key in keys if keys.count(key) > 1}
        if repeated:
            raise yaml.constructor.ConstructorError(
                None, None, f"repeated {repeated}", node.start_mark
            )
        return super().construct_mapping(node, deep)


def main() -> None:
    failures = []
    for name in sys.argv[1:]:
        try:
            list(yaml.load_all(Path(name).read_text(encoding="utf-8"), UniqueKeyLoader))
        except yaml.YAMLError as error:
            failures.append(f"{name}: {error}")
    if failures:
        sys.exit("\n".join(failures))


if __name__ == "__main__":
    main()
