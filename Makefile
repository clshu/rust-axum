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

.PHONY:  postgres postgres_stop postgres_nuke migrate_up migrate_down migrate_up_all migrate_down_all test_db_create migrate_up_all_test migrate_down_all_test
