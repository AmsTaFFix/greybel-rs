use greyhack_world_storage::{DomainSchema, SCHEMA_VERSIONS, Schema, TableSet};

use crate::support::schema::{CHILDREN, PARENTS, SCRATCH};

#[test]
fn should_assemble_the_schema_in_registration_order() {
    let mut schema = Schema::new();

    schema
        .register(PARENTS)
        .register(CHILDREN)
        .register(SCRATCH);

    assert_eq!(
        schema.sql(),
        format!(
            "{}{}{}{}",
            SCHEMA_VERSIONS.schema(),
            PARENTS.schema(),
            CHILDREN.schema(),
            SCRATCH.schema()
        )
    );
    assert_eq!(
        schema.tables(),
        ["schema_versions", "parents", "children", "scratch"]
    );
    assert_eq!(schema.sets().len(), 3);
}

#[test]
fn should_follow_a_different_registration_order() {
    let schema = Schema::new().with(SCRATCH).with(PARENTS);

    let tables = schema.tables();

    assert_eq!(tables, ["schema_versions", "scratch", "parents"]);
}

#[test]
fn should_collect_volatile_statements_in_registration_order() {
    let other = TableSet::volatile("DELETE FROM parents;\n");
    let schema = Schema::new().with(SCRATCH).with(PARENTS).with(other);

    let volatile = schema.volatile_sql();

    assert_eq!(volatile, "DELETE FROM scratch;\nDELETE FROM parents;\n");
    assert_eq!(other.tables(), &[] as &[&str]);
    assert_eq!(other.schema(), "");
}

#[test]
fn should_have_no_volatile_statements_without_volatile_tables() {
    let schema = Schema::new().with(PARENTS).with(CHILDREN);

    let volatile = schema.volatile_sql();

    assert_eq!(volatile, "");
}

#[test]
#[should_panic(expected = "table `parents` is registered twice")]
fn should_reject_a_table_registered_twice() {
    let mut schema = Schema::new();

    schema.register(PARENTS);

    schema.register(PARENTS);
}

#[test]
fn should_order_domains_by_dependencies_with_registration_order_breaking_ties() {
    let schema = Schema::new()
        .with_domain(DomainSchema::new("other", [SCRATCH]))
        .with_domain(DomainSchema::new("child", [CHILDREN]).with_dependencies(&["parent"]))
        .with_domain(DomainSchema::new("parent", [PARENTS]));

    let names = schema
        .domains()
        .iter()
        .map(|domain| domain.name)
        .collect::<Vec<_>>();

    assert_eq!(names, ["other", "parent", "child"]);
    assert_eq!(schema.sets(), [SCRATCH, PARENTS, CHILDREN]);
}

#[test]
#[should_panic(expected = "domain `child` depends on unknown domain `parent`")]
fn should_reject_an_unknown_domain_dependency() {
    let schema = Schema::new()
        .with_domain(DomainSchema::new("child", [CHILDREN]).with_dependencies(&["parent"]));

    let _ = schema.domains();
}

#[test]
#[should_panic(expected = "domain schema dependency cycle involving `left`, `right`")]
fn should_reject_a_domain_dependency_cycle() {
    let mut schema = Schema::new()
        .with_domain(DomainSchema::new("left", [PARENTS]).with_dependencies(&["right"]));

    schema.register_domain(DomainSchema::new("right", [CHILDREN]).with_dependencies(&["left"]));
}
