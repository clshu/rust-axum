include .env

POSTGRES_VOLUME := tvu_axum_data
POSTGRES_USER := postgres
POSTGRES_PASSWORD := postgres123

postgres:
	@echo "Starting PostgreSQL database (persistent volume: ${POSTGRES_VOLUME})..."
	@docker volume create ${POSTGRES_VOLUME} >/dev/null
	@docker run --name paxum \
		-e POSTGRES_USER=${POSTGRES_USER} \
		-e POSTGRES_PASSWORD=${POSTGRES_PASSWORD} \
		-v ${POSTGRES_VOLUME}:/var/lib/postgresql \
		--restart unless-stopped \
		-p 5431:5432 \
		-d postgres:18.3

postgres_stop:
	@echo "Stopping and removing paxum container (volume ${POSTGRES_VOLUME} preserved)..."
	@docker rm -f paxum >/dev/null 2>&1 || true

postgres_nuke:
	@echo "Removing paxum container AND deleting volume ${POSTGRES_VOLUME}..."
	@docker rm -f paxum >/dev/null 2>&1 || true
	@docker volume rm ${POSTGRES_VOLUME} >/dev/null 2>&1 || true

migrate_up:
	@echo "Running database migrations up 1 step..."
	migrate -path ./migrations -database ${DB_URL} up 1

migrate_down:
	@echo "Running database migrations down 1 step..."
	migrate -path ./migrations -database ${DB_URL} down 1

migrate_up_all:
	@echo "Running database migrations up all steps..."
	migrate -path ./migrations -database ${DB_URL} up

migrate_down_all:
	@echo "Running database migrations down all steps..."
	migrate -path ./migrations -database ${DB_URL} down


# -- Dev database (`cargo run` with SERVICE_ENV=dev)
DEV_DB_NAME := rust_axum_dev
DEV_DATA_DIR := data/dev
DEV_DATA_FILE = ${DEV_DATA_DIR}/${DEV_DB_NAME}.sql
DEV_PSQL = docker exec -i paxum psql -U ${POSTGRES_USER} -d ${DEV_DB_NAME} -v ON_ERROR_STOP=1 -q
# psql input that drops every table in the `public` schema (`\gexec` runs each generated DROP).
DROP_ALL_TABLES_SQL := SELECT format('DROP TABLE IF EXISTS public.%I CASCADE', tablename) FROM pg_tables WHERE schemaname = 'public' \gexec

# Drop every table (incl. schema_migrations). The next `cargo run` recreates them with the seed data.
dev_db_drop_tables:
	@echo "Dropping all tables in ${DEV_DB_NAME}..."
	@printf '%s\n' "${DROP_ALL_TABLES_SQL}" | ${DEV_PSQL}

# Export the tables and their data (incl. schema_migrations) to ${DEV_DATA_FILE}.
dev_db_export:
	@echo "Exporting ${DEV_DB_NAME} to ${DEV_DATA_FILE}..."
	@mkdir -p ${DEV_DATA_DIR}
	@docker exec paxum pg_dump -U ${POSTGRES_USER} -d ${DEV_DB_NAME} --no-owner --no-privileges \
		> ${DEV_DATA_FILE}.tmp || { rm -f ${DEV_DATA_FILE}.tmp; exit 1; }
	@mv ${DEV_DATA_FILE}.tmp ${DEV_DATA_FILE}

# Replace all tables of ${DEV_DB_NAME} with ${DEV_DATA_FILE}. Drop and restore run in one
# transaction: on any error, the database is left as it was.
dev_db_import:
	@test -f ${DEV_DATA_FILE} || { echo "No ${DEV_DATA_FILE}: run 'make dev_db_export' first."; exit 1; }
	@echo "Importing ${DEV_DATA_FILE} into ${DEV_DB_NAME} (replaces all tables)..."
	@{ printf '%s\n' "${DROP_ALL_TABLES_SQL}"; cat ${DEV_DATA_FILE}; } | ${DEV_PSQL} --single-transaction >/dev/null

# -- Test database (DB_URL_TEST)
TEST_DB_NAME := rust_axum_test

test_db_create:
	@echo "Creating test database ${TEST_DB_NAME}..."
	docker exec paxum createdb -U ${POSTGRES_USER} ${TEST_DB_NAME}

migrate_up_all_test:
	@echo "Running test database migrations up all steps..."
	migrate -path ./migrations -database ${DB_URL_TEST} up

migrate_down_all_test:
	@echo "Running test database migrations down all steps..."
	migrate -path ./migrations -database ${DB_URL_TEST} down

# -- Test coverage (cargo-llvm-cov). Needs the paxum container running, like `cargo test`.
# One-time setup: rustup component add llvm-tools-preview && cargo install cargo-llvm-cov
COVERAGE_LCOV := lcov.info

coverage_check_tool:
	@cargo llvm-cov --version >/dev/null 2>&1 || { echo "cargo-llvm-cov missing: run 'rustup component add llvm-tools-preview && cargo install cargo-llvm-cov'"; exit 1; }

# Run all tests with coverage, print a summary and write the HTML report to target/llvm-cov/html.
coverage: coverage_check_tool
	@echo "Running tests with coverage..."
	cargo llvm-cov --html
	@cargo llvm-cov report --summary-only
	@echo "HTML report: target/llvm-cov/html/index.html"

# Same, then open the HTML report in the browser.
coverage_open: coverage
	@open target/llvm-cov/html/index.html

# Write ${COVERAGE_LCOV} (for the VS Code "Coverage Gutters" extension or CI).
coverage_lcov: coverage_check_tool
	cargo llvm-cov --lcov --output-path ${COVERAGE_LCOV}

coverage_clean:
	cargo llvm-cov clean --workspace
	@rm -f ${COVERAGE_LCOV}

.PHONY:  postgres postgres_stop postgres_nuke migrate_up migrate_down migrate_up_all migrate_down_all dev_db_drop_tables dev_db_export dev_db_import test_db_create migrate_up_all_test migrate_down_all_test coverage_check_tool coverage coverage_open coverage_lcov coverage_clean
