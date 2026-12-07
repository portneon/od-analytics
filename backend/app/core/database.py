from collections.abc import Generator

from sqlalchemy import create_engine
from sqlalchemy.orm import DeclarativeBase, Session, sessionmaker

from app.core.config import settings


class Base(DeclarativeBase):
    pass


# use_native_hstore=False: skips psycopg2's post-connect hstore-type lookup query, which
# Neon's pooled (PgBouncer transaction-mode) endpoint kills with "SSL connection has been
# closed unexpectedly" -- a session-level query the pooler doesn't tolerate. The app never
# uses the hstore type, so this loses nothing.
engine = create_engine(settings.DATABASE_URL, pool_pre_ping=True, future=True, use_native_hstore=False)
SessionLocal = sessionmaker(bind=engine, autoflush=False, autocommit=False, future=True)


def get_db() -> Generator[Session, None, None]:
    db = SessionLocal()
    try:
        yield db
    finally:
        db.close()
