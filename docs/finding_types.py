"""Shared types for generated finding docs."""

from __future__ import annotations

from dataclasses import dataclass
from enum import StrEnum


class FindingGroupTitle(StrEnum):
    API_CLARITY = "API Clarity and Constants"
    COMPLEXITY = "Complexity and Control Flow"
    RESPONSIBILITY = "Size and Responsibility"
    COUPLING = "Coupling and Cohesion"
    DATA_MODELING = "Type and Data Modeling"
    MUTATION = "Mutation and State"
    PERFORMANCE = "Performance"
    OTHER = "Other"


class SmellTerm(StrEnum):
    BOOLEAN_BLINDNESS = "boolean_blindness"
    DATA_CLUMP = "data_clump"
    DEEP_NESTING = "deep_nesting"
    DEFENSIVE_FALLBACK = "defensive_fallback"
    DEPENDENCY_REIMPLEMENTATION = "dependency_reimplementation"
    DIVERGENT_ABSTRACTION = "divergent_abstraction"
    DIVERGENT_CHANGE = "divergent_change"
    FEATURE_ENVY = "feature_envy"
    FIXTURE_ECHO_ASSERTION = "fixture_echo_assertion"
    GOD_MODULE = "god_module"
    HEAVY_NESTED_FUNCTION = "heavy_nested_function"
    HIGH_COGNITIVE_COMPLEXITY = "high_cognitive_complexity"
    HIGH_COMPLEXITY = "high_complexity"
    IMPLICIT_SCHEMA = "implicit_schema"
    INAPPROPRIATE_INTIMACY = "inappropriate_intimacy"
    LARGE_CLASS = "large_class"
    LITERAL_MEMBERSHIP = "literal_membership"
    LONG_FUNCTION = "long_function"
    LONG_PARAMETER_LIST = "long_parameter_list"
    LOOSE_TYPING = "loose_typing"
    MAGIC_NUMBERS = "magic_numbers"
    MAGIC_STRING_DEFAULT = "magic_string_default"
    MESSAGE_CHAIN = "message_chain"
    MOCKED_SUBJECT = "mocked_subject"
    MUTATED_PARAMETER = "mutated_parameter"
    NAME_PROMISE_MISMATCH = "name_promise_mismatch"
    NARRATING_CODE = "narrating_code"
    N_PLUS_ONE_CALL = "n_plus_one_call"
    NESTED_LOOP = "nested_loop"
    NESTED_TERNARY = "nested_ternary"
    REASSIGNED_PARAMETER = "reassigned_parameter"
    REDUNDANT_VALIDATION = "redundant_validation"
    REDUNDANT_WRAPPER_CHAIN = "redundant_wrapper_chain"
    REFUSED_BEQUEST = "refused_bequest"
    REPEATED_ITERATION = "repeated_iteration"
    REPEATED_KIND_DISPATCH = "repeated_kind_dispatch"
    SHOTGUN_SURGERY_HAZARD = "shotgun_surgery_hazard"
    SIBLING_HELPER_REDEFINITION = "sibling_helper_redefinition"
    SORT_IN_LOOP = "sort_in_loop"
    SPLIT_VARIABLE = "split_variable"
    SWALLOWED_ERROR_SENTINEL = "swallowed_error_sentinel"
    STUB_SHIPPED = "stub_shipped"
    TOO_MANY_RETURNS = "too_many_returns"
    TUPLE_PACKING = "tuple_packing"
    TYPE_ESCAPE_CAST = "type_escape_cast"
    UNNECESSARY_NESTED_IF = "unnecessary_nested_if"
    WEAK_TEST_ORACLE = "weak_test_oracle"


FindingGroup = tuple[FindingGroupTitle, tuple[SmellTerm, ...]]


@dataclass(frozen=True)
class Smell:
    kind: str
    term: SmellTerm
    title: str
    explanation: str
