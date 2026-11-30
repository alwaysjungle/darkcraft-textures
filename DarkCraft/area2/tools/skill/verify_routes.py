"""Check reachability and recovery in a finite, explicitly modeled route ledger."""

import argparse
from collections import defaultdict, deque
from dataclasses import dataclass
import json
from pathlib import Path
import sys


Values = tuple[int, ...]
State = tuple[str, Values]
Assignments = tuple[tuple[int, int], ...]
LITERAL_TYPES = (str, int, bool, type(None))


@dataclass(frozen=True)
class Edge:
    name: str
    destination: str
    guard: Assignments
    changes: Assignments
    recovery: bool


@dataclass(frozen=True)
class Model:
    variables: dict[str, list]
    starts: list[State]
    outgoing: dict[str, list[Edge]]
    goals: dict[str, list[Assignments]]


def unique_object(pairs):
    obj = {}
    for key, value in pairs:
        if key in obj:
            raise ValueError(f"duplicate JSON key {key!r}")
        obj[key] = value
    return obj


def fields(data, label, required=(), optional=()):
    if not isinstance(data, dict):
        raise ValueError(f"{label} must be an object")
    missing = set(required) - data.keys()
    unknown = data.keys() - set(required) - set(optional)
    if missing:
        raise ValueError(f"{label} is missing: {', '.join(sorted(missing))}")
    if unknown:
        raise ValueError(f"{label} has unknown fields: {', '.join(sorted(unknown))}")
    return data


def rows(data, label, *, nonempty=False):
    if not isinstance(data, list) or (nonempty and not data):
        description = "a nonempty array" if nonempty else "an array"
        raise ValueError(f"{label} must be {description}")
    return data


def name(value, label):
    if not isinstance(value, str) or not value.strip():
        raise ValueError(f"{label} must be a nonempty string")
    return value


def parse_model(data):
    root = fields(data, "model", ("locations", "variables", "starts", "edges", "goals"), ("recovery_edges",))
    locations = rows(root["locations"], "locations", nonempty=True)
    known = {name(value, f"locations[{i}]") for i, value in enumerate(locations)}
    if len(known) != len(locations):
        raise ValueError("locations contains duplicate names")

    variables = root["variables"]
    if not isinstance(variables, dict):
        raise ValueError("variables must be an object of named literal domains")
    domains = {}
    positions = {key: i for i, key in enumerate(variables)}
    for key, values in variables.items():
        name(key, "variable name")
        domains[key] = {}
        for i, value in enumerate(rows(values, f"variables.{key}", nonempty=True)):
            if type(value) not in LITERAL_TYPES:
                raise ValueError(f"variables.{key}[{i}] must be a string, integer, boolean or null")
            token = (type(value), value)
            if token in domains[key]:
                raise ValueError(f"variables.{key} contains a duplicate literal")
            domains[key][token] = i

    def location(value, label):
        if name(value, label) not in known:
            raise ValueError(f"{label} references unknown location {value!r}")
        return value

    def assignments(data, label, *, complete=False):
        names = tuple(variables)
        data = fields(data, label, required=names if complete else (), optional=names)
        result = []
        for key in variables:
            if key not in data:
                continue
            value = data[key]
            token = (type(value), value)
            if type(value) not in LITERAL_TYPES or token not in domains[key]:
                raise ValueError(f"{label}.{key} is outside the variable's literal domain")
            result.append((positions[key], domains[key][token]))
        return tuple(result)

    starts = []
    for i, row in enumerate(rows(root["starts"], "starts", nonempty=True)):
        label = f"starts[{i}]"
        row = fields(row, label, ("location", "values"))
        values = assignments(row["values"], f"{label}.values", complete=True)
        starts.append((location(row["location"], f"{label}.location"), tuple(value for _, value in values)))
    if len(set(starts)) != len(starts):
        raise ValueError("starts contains duplicate states")

    goals = defaultdict(list)
    for i, row in enumerate(rows(root["goals"], "goals", nonempty=True)):
        label = f"goals[{i}]"
        row = fields(row, label, ("location",), ("when",))
        goals[location(row["location"], f"{label}.location")].append(
            assignments(row.get("when", {}), f"{label}.when")
        )

    outgoing = defaultdict(list)
    edge_names = set()
    for section in ("edges", "recovery_edges"):
        for i, row in enumerate(rows(root.get(section, []), section)):
            label = f"{section}[{i}]"
            row = fields(row, label, ("id", "from", "to"), ("when", "set"))
            edge_name = name(row["id"], f"{label}.id")
            if edge_name in edge_names:
                raise ValueError(f"duplicate edge ID {edge_name!r}")
            edge_names.add(edge_name)
            source = location(row["from"], f"{label}.from")
            outgoing[source].append(Edge(
                edge_name,
                location(row["to"], f"{label}.to"),
                assignments(row.get("when", {}), f"{label}.when"),
                assignments(row.get("set", {}), f"{label}.set"),
                section == "recovery_edges",
            ))
    return Model(variables, starts, outgoing, goals)


def matches(values, guard):
    return all(values[position] == value for position, value in guard)


def explore(model, max_states):
    if len(model.starts) > max_states:
        raise ValueError(f"reachable-state limit of {max_states} exceeded by the start states. No verdict.")
    pending = deque(model.starts)
    parents = dict.fromkeys(model.starts)
    incoming = defaultdict(list)
    successes = []
    while pending:
        state = pending.popleft()
        place, values = state
        if any(matches(values, guard) for guard in model.goals.get(place, ())):
            successes.append(state)
            continue
        for edge in model.outgoing.get(place, ()):
            if not matches(values, edge.guard):
                continue
            changed = list(values)
            for position, value in edge.changes:
                changed[position] = value
            destination = edge.destination, tuple(changed)
            incoming[destination].append((state, edge))
            if destination not in parents:
                if len(parents) == max_states:
                    raise ValueError(f"reachable-state limit of {max_states} exceeded. No verdict.")
                parents[destination] = (state, edge)
                pending.append(destination)

    can_finish = set(successes)
    pending.extend(successes)
    while pending:
        state = pending.popleft()
        for origin, _ in incoming[state]:
            if origin not in can_finish:
                can_finish.add(origin)
                pending.append(origin)
    return parents, incoming, can_finish


def render_state(model, state):
    place, values = state
    decoded = {
        key: domain[value]
        for (key, domain), value in zip(model.variables.items(), values)
    }
    return f"{json.dumps(place)} {json.dumps(decoded)}"


def print_trace(model, state, parents, final_step):
    steps = []
    if final_step:
        previous, edge = final_step
        steps.append((edge, state))
        state = previous
    while parents[state] is not None:
        previous, edge = parents[state]
        steps.append((edge, state))
        state = previous
    print(f"  {render_state(model, state)}")
    for edge, destination in reversed(steps):
        marker = " [recovery]" if edge.recovery else ""
        print(f"  -- {json.dumps(edge.name)}{marker} --> {render_state(model, destination)}")


def verify(model, max_states):
    parents, incoming, can_finish = explore(model, max_states)
    stranded = [state for state in parents if state not in can_finish]
    losing_starts = [state for state in model.starts if state not in can_finish]
    print(f"Reachable states: {len(parents)}")
    print(f"States with no path to a goal: {len(stranded)}")
    print(f"Starts with no path to a goal: {len(losing_starts)} of {len(model.starts)}")
    for state in losing_starts:
        print(f"  {render_state(model, state)}")
    if not stranded:
        print("PASS: every reachable state has a modeled path to a goal.")
        return 0

    # Prefer a losing commitment over a start that was already stranded.
    commitment = next(
        ((target, step) for target in stranded for step in incoming[target] if step[0] in can_finish),
        None,
    )
    state, final_step = commitment if commitment else (stranded[0], None)
    print("FAIL: witnessed state without a route to a goal:")
    print_trace(model, state, parents, final_step)
    return 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ledger", type=Path, help="JSON route ledger")
    parser.add_argument("--max-states", type=int, default=10_000, help="reachable-state limit (default: %(default)s)")
    args = parser.parse_args()
    if args.max_states < 1:
        parser.error("--max-states must be a positive integer")
    try:
        data = json.loads(args.ledger.read_text(encoding="utf-8-sig"), object_pairs_hook=unique_object)
        return verify(parse_model(data), args.max_states)
    except (OSError, ValueError, RecursionError) as error:
        print(f"ERROR: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
