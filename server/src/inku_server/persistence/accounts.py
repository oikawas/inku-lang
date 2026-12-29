"""User-account read and authentication persistence owner."""

from __future__ import annotations

from collections.abc import Callable, Collection, Mapping
from dataclasses import dataclass
from hashlib import pbkdf2_hmac
import json
import secrets
from contextlib import nullcontext
from typing import Any

from sqlalchemy import or_, select, text

from ..error_detail import (
    CURRENT_PASSWORD_INVALID_DETAIL,
    LAST_ADMINISTRATOR_DETAIL,
    USER_HAS_HISTORY_DETAIL,
    USER_IS_LINEAGE_ORIGIN_DETAIL,
    CodedValueError,
)
from .access import has_permission_group
from .schema import (
    AppSettingRow,
    ExternalIdentityRow,
    HistoryAclRow,
    HistoryRow,
    LineageEdgeRow,
    LineageNodeRow,
    OkugakiRow,
    PermissionGroupRow,
    PipelineCandidateExecutionRow,
    PipelineHistoryLinkRow,
    ProviderObservationRow,
    UnreadWordRow,
    UserAccountRow,
    UserGroupRow,
    UserPermissionGroupRow,
    UserSessionRow,
    VariationAuthorityActionRow,
    VariationAuthorityRow,
)

# The shared pipeline's tables, every one keyed by the owning account alone:
# drafts (their descriptions and DDL), acknowledged commits, resumable
# executions, captured provider requests and responses, and the links from a
# saved performance back to its authoring revision. Nothing outside the account
# can reach them, so once the account is gone they are only a copy of its
# writing that nobody can open or delete.
_OWNER_KEYED_PIPELINE_ROWS = (
    PipelineHistoryLinkRow,
    PipelineCandidateExecutionRow,
    ProviderObservationRow,
    VariationAuthorityActionRow,
    VariationAuthorityRow,
)


class LastAdministratorError(CodedValueError):
    """The change would leave no account in `admins`.

    Nothing inside the product can undo that: the settings that grant `admins`
    are themselves `admins`-only, `inku-admin` only resets passwords, and
    single-user mode keeps refusing requests on a database without one.
    """

    def __init__(self) -> None:
        super().__init__(LAST_ADMINISTRATOR_DETAIL)


def hash_password(password: str) -> str:
    if not password:
        raise ValueError("password is required")
    salt = secrets.token_bytes(16)
    iterations = 310_000
    digest = pbkdf2_hmac("sha256", password.encode("utf-8"), salt, iterations)
    return f"pbkdf2_sha256${iterations}${salt.hex()}${digest.hex()}"


def verify_password(password: str, stored_hash: str) -> bool:
    try:
        algorithm, iterations_raw, salt_hex, digest_hex = stored_hash.split("$", 3)
        if algorithm != "pbkdf2_sha256":
            return False
        iterations = int(iterations_raw)
        # Imported or corrupted credential rows must fail closed before they
        # reach the KDF; non-positive costs otherwise raise during login.
        if iterations <= 0:
            return False
        salt = bytes.fromhex(salt_hex)
        expected = bytes.fromhex(digest_hex)
    except Exception:  # noqa: BLE001
        return False
    try:
        actual = pbkdf2_hmac("sha256", password.encode("utf-8"), salt, iterations)
    except (OverflowError, ValueError):
        return False
    return secrets.compare_digest(actual, expected)


DUMMY_PASSWORD_HASH = hash_password("inku-nonexistent-account-timing-guard")


@dataclass(frozen=True)
class BootstrapAdminPasswordResolver:
    getenv_fn: Callable[[str, str | None], str | None]

    def resolve(self) -> str | None:
        # An empty value means unset, not a zero-length password: compose interpolation
        # (${VAR:-}) and env-file templates hand one over whenever the operator left the
        # field blank. Raising there would fail startup on an empty database, where the
        # bootstrap admin is the only thing that reads this.
        password = self.getenv_fn("INKU_BOOTSTRAP_ADMIN_PASSWORD", None)
        if password:
            if len(password) < 8:
                raise ValueError(
                    "INKU_BOOTSTRAP_ADMIN_PASSWORD must be at least 8 characters"
                )
            return password

        allow_insecure = self.getenv_fn(
            "INKU_ALLOW_INSECURE_BOOTSTRAP_ADMIN", ""
        ).lower() in {"1", "true", "yes"}
        if allow_insecure:
            return "inku-admin"
        return None


@dataclass(frozen=True)
class BootstrapAdminSeeder:
    session_factory: Callable[[], Any]
    bootstrap_password_fn: Callable[[], str | None]
    hash_password_fn: Callable[[str], str]
    derived_role_fn: Callable[[Collection[str]], str]
    set_permission_groups_fn: Callable[[Any, UserAccountRow, Collection[str]], Any]
    uuid_fn: Callable[[], Any]
    now_ms_fn: Callable[[], int]
    getenv_fn: Callable[[str, str], str | None]

    def ensure(self, session: Any | None = None) -> None:
        if session is not None:
            self._ensure(session, owns_session=False)
            return
        with self.session_factory() as owned_session:
            self._ensure(owned_session, owns_session=True)

    def _ensure(self, session: Any, *, owns_session: bool) -> None:
        if session.query(UserAccountRow).first():
            return
        group = session.query(UserGroupRow).order_by(UserGroupRow.name.asc()).first()
        password = self.bootstrap_password_fn()
        if password is None:
            return
        row = UserAccountRow(
            id=str(self.uuid_fn()),
            username=self.getenv_fn("INKU_BOOTSTRAP_ADMIN_USERNAME", "admin"),
            email=self.getenv_fn("INKU_BOOTSTRAP_ADMIN_EMAIL", "admin@local"),
            password_hash=self.hash_password_fn(password),
            role=self.derived_role_fn(["admins"]),
            group_id=group.id if group else None,
            at=self.now_ms_fn(),
        )
        session.add(row)
        session.flush()
        self.set_permission_groups_fn(session, row, ["admins"])
        if owns_session:
            session.commit()
        else:
            session.flush()


@dataclass(frozen=True)
class AccountOwnerResolver:
    session_factory: Callable[[], Any]

    def oldest_admin_id(self, session: Any) -> str | None:
        """The administrator who has been here longest.

        Shared by the history-owner fallback and by single-user mode so the two
        can never drift into naming different people.
        """
        admin = (
            session.query(UserAccountRow)
            .join(
                UserPermissionGroupRow,
                UserPermissionGroupRow.user_id == UserAccountRow.id,
            )
            .join(
                PermissionGroupRow,
                PermissionGroupRow.id == UserPermissionGroupRow.permission_group_id,
            )
            .filter(PermissionGroupRow.name == "admins")
            .order_by(UserAccountRow.at.asc(), UserAccountRow.id.asc())
            .first()
        )
        return admin.id if admin else None

    def history_owner_user_id(self, session: Any | None = None) -> str | None:
        if session is not None:
            return self._history_owner_user_id(session)
        with self.session_factory() as owned_session:
            return self._history_owner_user_id(owned_session)

    def _history_owner_user_id(self, session: Any) -> str | None:
        admin_id = self.oldest_admin_id(session)
        if admin_id:
            return admin_id
        user = (
            session.query(UserAccountRow)
            .order_by(UserAccountRow.at.asc(), UserAccountRow.id.asc())
            .first()
        )
        return user.id if user else None


@dataclass(frozen=True)
class SingleUserModeResolver:
    getenv_fn: Callable[[str], str | None]

    def enabled(self) -> bool:
        """Whether this server runs as one person's own.

        Off unless explicitly asked for: a deployment that merely upgrades must
        not quietly lose its login screen.  The distribution turns it on in its
        own compose file, not here.

        An empty value reads as unset, matching how _bootstrap_admin_password
        treats a blank field handed over by compose interpolation.

        This is the only reader of the variable.  deps.py and the /api/info
        banner both come through here, so the guard and what the banner claims
        cannot disagree.
        """
        value = self.getenv_fn("INKU_SINGLE_USER")
        if value is None:
            return False
        return value.strip().lower() in {"1", "true", "yes", "on"}


@dataclass(frozen=True)
class SingleUserAccountCreator:
    session_factory: Callable[[], Any]
    ensure_default_user_group_fn: Callable[[], None]
    ensure_permission_groups_fn: Callable[[], None]
    bootstrap_password_fn: Callable[[], str | None]
    random_password_fn: Callable[[int], str]
    hash_password_fn: Callable[[str], str]
    derived_role_fn: Callable[[Collection[str]], str]
    set_permission_groups_fn: Callable[[Any, UserAccountRow, Collection[str]], Any]
    uuid_fn: Callable[[], Any]
    now_ms_fn: Callable[[], int]
    getenv_fn: Callable[[str, str], str | None]

    def create(self) -> str | None:
        """Make the one account an empty database is missing.

        Only ever reached when there is no account at all: with no bootstrap
        password set, _ensure_bootstrap_admin leaves the database empty and the
        first request would have nobody to be.
        """
        self.ensure_default_user_group_fn()
        self.ensure_permission_groups_fn()
        with self.session_factory() as session:
            if session.query(UserAccountRow).first():
                return None
            group = session.query(UserGroupRow).order_by(UserGroupRow.name.asc()).first()
            # No bootstrap password means nobody chose one.  The account still
            # needs a hash, so it gets an unusable random one; the UI tells the
            # owner to set a password before they ever turn single-user mode off,
            # because that password is the only way back in.
            password = self.bootstrap_password_fn() or self.random_password_fn(32)
            row = UserAccountRow(
                id=str(self.uuid_fn()),
                username=self.getenv_fn("INKU_BOOTSTRAP_ADMIN_USERNAME", "admin"),
                email=self.getenv_fn("INKU_BOOTSTRAP_ADMIN_EMAIL", "admin@local"),
                password_hash=self.hash_password_fn(password),
                role=self.derived_role_fn(["admins"]),
                group_id=group.id if group else None,
                at=self.now_ms_fn(),
            )
            session.add(row)
            session.flush()
            # The account and its admins membership are one bootstrap fact. If the
            # membership fails, committing the account alone would make every later
            # startup see a user while leaving single-user mode without an owner.
            self.set_permission_groups_fn(session, row, ["admins"])
            session.commit()
            return row.id


@dataclass(frozen=True)
class SingleUserAccountResolver:
    pin_store: Any
    get_user_fn: Callable[[str], dict | None]
    session_factory: Callable[[], Any]
    oldest_admin_id_fn: Callable[[Any], str | None]
    create_account_fn: Callable[[], str | None]

    def resolve(self) -> dict | None:
        """The account this server belongs to, or None when it has none.

        Resolution is pinned rather than derived on every call.  A derived answer
        moves the moment the oldest administrator is deleted, which would read as
        "my works disappeared"; a pinned one is a row in the same database, so a
        restored backup brings the same person back with it.

        The pin holds the account id, not its name, because the name can be
        changed from the settings screen.
        """
        pinned = self.pin_store.get()
        if pinned:
            user = self.get_user_fn(pinned)
            if user:
                return user
        with self.session_factory() as session:
            user_id = self.oldest_admin_id_fn(session)
            if user_id is None and session.query(UserAccountRow).first():
                # Accounts exist but none of them administers.  Single-user mode
                # has nobody to hand the server to, so the login screen stays.
                return None
        if user_id is None:
            user_id = self.create_account_fn()
        if user_id is None:
            return None
        user = self.get_user_fn(user_id)
        if user is None:
            return None
        self.pin_store.update(user_id)
        return user


@dataclass(frozen=True)
class SingleUserPinUpdater:
    mode_enabled_fn: Callable[[], bool]
    session_factory: Callable[[], Any]
    permission_groups_of_fn: Callable[[Any, str], Collection[str]]
    pin_store: Any
    status_fn: Callable[[], dict]

    def update(self, user_id: str) -> dict:
        """Move the pin to another account. Raises ValueError when it may not move.

        Only an account holding `admins` may receive it. Anyone else would open the
        app to a settings screen they cannot reach, unable to change the LLM
        connection -- which is the whole point of a server that belongs to one
        person.

        Sessions already open are left alone deliberately. The pin decides who the
        NEXT automatic login becomes; revoking the current one would drop whoever is
        working right now, and the person moving the pin is usually that person.
        """
        if not self.mode_enabled_fn():
            # Nothing reads the pin when the mode is off, so writing it would look
            # like it had taken effect and change nothing.
            raise ValueError("single-user mode is not enabled")
        with self.session_factory() as session:
            row = session.get(UserAccountRow, user_id)
            if row is None:
                raise ValueError("user not found")
            if "admins" not in self.permission_groups_of_fn(session, user_id):
                raise ValueError("the single user must hold the admins permission group")
        self.pin_store.update(user_id)
        return self.status_fn()


@dataclass(frozen=True)
class SingleUserPinStatusReader:
    pin_store: Any
    get_user_fn: Callable[[str], dict | None]
    session_factory: Callable[[], Any]
    permission_groups_of_fn: Callable[[Any, str], Collection[str]]
    mode_enabled_fn: Callable[[], bool]

    def read(self) -> dict:
        """Who the app opens as, and who it could open as instead."""
        pinned_id = self.pin_store.get()
        pinned = self.get_user_fn(pinned_id) if pinned_id else None
        with self.session_factory() as session:
            eligible = [
                {"id": row.id, "username": row.username}
                for row in session.query(UserAccountRow).order_by(UserAccountRow.at.asc()).all()
                if "admins" in self.permission_groups_of_fn(session, row.id)
            ]
        return {
            "enabled": self.mode_enabled_fn(),
            "user_id": pinned_id,
            "username": pinned["username"] if pinned else None,
            "eligible": eligible,
        }


def loads_or_none(raw: str | None):
    """The stored JSON, or None when there is nothing readable stored.

    None and a stored empty list have to stay apart: the first is an account
    that never answered and takes the default, the second is an account that
    asked for nothing.
    """
    if not raw:
        return None
    try:
        return json.loads(raw)
    except json.JSONDecodeError:
        return None


@dataclass(frozen=True)
class UserAccountProjector:
    object_session_fn: Callable[[UserAccountRow], Any]
    permission_groups_of_fn: Callable[[Any, str], list[str]]
    permission_group_labels: Mapping[str, str]
    ui_modes: Collection[str]
    ui_custom_keys: Collection[str]
    settings_tabs: Collection[str]
    normalize_history_strip_fields_fn: Callable[[Any], list[str]]
    normalize_user_model_settings_fn: Callable[[Any], dict]

    def project(self, row: UserAccountRow, group_name: str | None = None) -> dict:
        # Read the memberships through the row's own session rather than defaulting
        # to an empty list when there is none: an actor that silently came back with
        # no permission groups would be refused everywhere, and nothing would say why.
        session = self.object_session_fn(row)
        if session is None:
            raise RuntimeError("_user_to_dict needs an attached row to read permission groups")
        permission_groups = self.permission_groups_of_fn(session, row.id)

        try:
            model_settings = json.loads(row.model_settings or "{}")
        except json.JSONDecodeError:
            model_settings = {}
        try:
            ui_custom_raw = json.loads(row.ui_custom or "{}")
        except json.JSONDecodeError:
            ui_custom_raw = {}
        ui_custom = (
            {
                key: value
                for key, value in ui_custom_raw.items()
                if key in self.ui_custom_keys and isinstance(value, bool)
            }
            if isinstance(ui_custom_raw, dict)
            else {}
        )
        history_strip_fields = self.normalize_history_strip_fields_fn(
            loads_or_none(row.history_strip_fields)
        )
        return {
            "id": row.id,
            "username": row.username,
            "email": row.email,
            "permission_groups": permission_groups,
            "permission_group_labels": [
                self.permission_group_labels.get(name, name) for name in permission_groups
            ],
            "group_id": row.group_id,
            "group_name": group_name,
            "ui_theme": row.ui_theme if row.ui_theme in {"light", "dark"} else "light",
            "ui_mode": row.ui_mode if row.ui_mode in self.ui_modes else "simple",
            "ui_custom": ui_custom,
            "history_strip_fields": history_strip_fields,
            "tooltips_enabled": row.tooltips_enabled is not False,
            "download_folder_enabled": row.download_folder_enabled is True,
            "download_folder_name": row.download_folder_name,
            "settings_tab": row.settings_tab if row.settings_tab in self.settings_tabs else "models",
            "model_settings": self.normalize_user_model_settings_fn(model_settings),
            "image_generation_count": row.image_generation_count or 0,
            "at": row.at,
        }


@dataclass(frozen=True)
class AccountActorReader:
    session_factory: Callable[[], Any]
    permission_groups_of_fn: Callable[[Any, str], list[str]]

    def get(self, user_id: str) -> dict:
        with self.session_factory() as session:
            row = session.query(UserAccountRow).filter(UserAccountRow.id == user_id).first()
            if row is None:
                # No account, no groups: falls through to the owner-only branch of
                # every predicate. An unknown id must never widen anything.
                return {"id": user_id, "permission_groups": [], "group_id": None}
            return {
                "id": user_id,
                "permission_groups": self.permission_groups_of_fn(session, user_id),
                "group_id": row.group_id,
            }


@dataclass(frozen=True)
class UserAccountReader:
    session_factory: Callable[[], Any]
    user_to_dict_fn: Callable[[UserAccountRow, str | None], dict]
    verify_password_fn: Callable[[str, str], bool]
    dummy_password_hash: str

    def list_users(self) -> list[dict]:
        with self.session_factory() as session:
            rows = (
                session.query(UserAccountRow, UserGroupRow.name)
                .outerjoin(UserGroupRow, UserAccountRow.group_id == UserGroupRow.id)
                .order_by(UserAccountRow.username.asc())
                .all()
            )
            return [self.user_to_dict_fn(row, group_name) for row, group_name in rows]

    def get_user(self, user_id: str) -> dict | None:
        with self.session_factory() as session:
            row = session.get(UserAccountRow, user_id)
            if not row:
                return None
            group_name = session.get(UserGroupRow, row.group_id).name if row.group_id else None
            return self.user_to_dict_fn(row, group_name)

    def authenticate_user(self, username: str, password: str) -> dict | None:
        with self.session_factory() as session:
            row = (
                session.query(UserAccountRow)
                .filter(UserAccountRow.username == username.strip())
                .first()
            )
            stored_hash = row.password_hash if row is not None else self.dummy_password_hash
            password_matches = self.verify_password_fn(password, stored_hash)
            if row is None or not password_matches:
                return None
            group_name = session.get(UserGroupRow, row.group_id).name if row.group_id else None
            return self.user_to_dict_fn(row, group_name)

    def list_users_for_actor(self, actor: dict) -> list[dict]:
        if has_permission_group(actor, "admins"):
            return self.list_users()
        if has_permission_group(actor, "leaders") and actor.get("group_id"):
            with self.session_factory() as session:
                rows = (
                    session.query(UserAccountRow, UserGroupRow.name)
                    .outerjoin(UserGroupRow, UserAccountRow.group_id == UserGroupRow.id)
                    .filter(UserAccountRow.group_id == actor["group_id"])
                    .order_by(UserAccountRow.username.asc())
                    .all()
                )
                return [self.user_to_dict_fn(row, group_name) for row, group_name in rows]
        return []

    def list_group_peers(self, user_id: str) -> list[dict]:
        """The caller's own organisation group, as names to share a work with.

        Id and display name only, and only the caller's own group. Sharing needs a
        way to name a person, and the account listing is a member manager's -- the
        owner of a work usually is not one, so before this they had to be told a raw
        id and paste it. Opening the whole listing instead would put every name on
        the server in front of everyone, to solve a problem that stops at the
        organisation boundary.

        An account with no organisation group gets an empty list, not everyone.
        """
        with self.session_factory() as session:
            row = session.get(UserAccountRow, user_id)
            if row is None or not row.group_id:
                return []
            peers = (
                session.query(UserAccountRow)
                .filter(
                    UserAccountRow.group_id == row.group_id,
                    UserAccountRow.id != user_id,  # sharing with oneself is not a thing
                )
                .order_by(UserAccountRow.username.asc())
                .all()
            )
            return [{"id": peer.id, "username": peer.username} for peer in peers]


@dataclass(frozen=True)
class UserAccountCreator:
    session_factory: Callable[[], Any]
    uuid_fn: Callable[[], Any]
    now_fn: Callable[[], int]
    hash_password_fn: Callable[[str], str]
    normalize_permission_groups_fn: Callable[[list[str]], list[str]]
    derived_role_fn: Callable[[list[str]], str]
    set_permission_groups_fn: Callable[[Any, UserAccountRow, list[str]], list[str]]
    user_to_dict_fn: Callable[[UserAccountRow, str | None], dict]

    def add_user(
        self,
        username: str,
        email: str,
        password: str,
        permission_groups: list[str],
        group_id: str | None,
    ) -> dict:
        username = username.strip()
        email = email.strip()
        if not username:
            raise ValueError("username is required")
        if not email:
            raise ValueError("email is required")
        wanted = self.normalize_permission_groups_fn(permission_groups)
        row = UserAccountRow(
            id=str(self.uuid_fn()),
            username=username,
            email=email,
            password_hash=self.hash_password_fn(password),
            role=self.derived_role_fn(wanted),
            group_id=group_id,
            at=self.now_fn(),
        )
        with self.session_factory() as session:
            if group_id and not session.get(UserGroupRow, group_id):
                raise ValueError("group not found")
            session.add(row)
            # Keep the account and its permission memberships in one transaction.
            # The flush validates the account row without making a partial user visible.
            session.flush()
            self.set_permission_groups_fn(session, row, wanted)
            session.commit()
            session.refresh(row)
            group_name = session.get(UserGroupRow, row.group_id).name if row.group_id else None
            return self.user_to_dict_fn(row, group_name)


@dataclass(frozen=True)
class UserAccountUpdater:
    session_factory: Callable[[], Any]
    hash_password_fn: Callable[[str], str]
    set_permission_groups_fn: Callable[[Any, UserAccountRow, list[str]], list[str]]
    has_permission_group_fn: Callable[[dict, str], bool]
    holds_no_elevated_group_fn: Callable[[Any], Any]
    user_to_dict_fn: Callable[[UserAccountRow, str | None], dict]
    unset: object
    # Asked after a membership change, inside the same transaction.
    admin_remains_fn: Callable[[Any], bool] | None = None
    # Signs the account out everywhere when its password is set.
    end_sessions_fn: Callable[..., int] | None = None
    verify_password_fn: Callable[[str, str], bool] = verify_password

    def update_user(
        self,
        user_id: str,
        *,
        username: str | None = None,
        email: str | None = None,
        password: str | None = None,
        current_password: str | None = None,
        permission_groups: list[str] | None = None,
        group_id: str | None | object = None,
        actor: dict | None = None,
    ) -> dict | None:
        with self.session_factory() as session:
            query = session.query(UserAccountRow).filter(UserAccountRow.id == user_id)
            if actor is not None and not self.has_permission_group_fn(actor, "admins"):
                if not self.has_permission_group_fn(actor, "leaders") or not actor.get("group_id"):
                    return None
                query = query.filter(
                    UserAccountRow.group_id == actor["group_id"],
                    self.holds_no_elevated_group_fn(session),
                )
            row = query.first()
            if not row:
                return None
            if password and actor is not None:
                admin_override = self.has_permission_group_fn(actor, "admins") and actor.get("id") != row.id
                if not admin_override and (
                    not current_password or not self.verify_password_fn(current_password, row.password_hash)
                ):
                    raise CodedValueError(CURRENT_PASSWORD_INVALID_DETAIL)
            if username is not None:
                username = username.strip()
                if not username:
                    raise ValueError("username is required")
                row.username = username
            if email is not None:
                email = email.strip()
                if not email:
                    raise ValueError("email is required")
                row.email = email
            if password is not None and password:
                row.password_hash = self.hash_password_fn(password)
                # A reset is how an administrator locks out whoever learned the
                # old password; sessions signed in with it would outlive it.
                if self.end_sessions_fn is not None:
                    self.end_sessions_fn(session, row.id)
            if permission_groups is not None:
                self.set_permission_groups_fn(session, row, permission_groups)
                if self.admin_remains_fn is not None and not self.admin_remains_fn(session):
                    raise LastAdministratorError()
            if group_id is not self.unset:
                group_id = group_id if isinstance(group_id, str) else None
                if group_id and not session.get(UserGroupRow, group_id):
                    raise ValueError("group not found")
                row.group_id = group_id or None
            session.commit()
            session.refresh(row)
            group_name = session.get(UserGroupRow, row.group_id).name if row.group_id else None
            return self.user_to_dict_fn(row, group_name)


@dataclass(frozen=True)
class CurrentUserProfileUpdater:
    session_factory: Callable[[], Any]
    verify_password_fn: Callable[[str, str], bool]
    hash_password_fn: Callable[[str], str]
    user_to_dict_fn: Callable[[UserAccountRow, str | None], dict]
    # Signs the account out of its other sessions when the password changes.
    end_sessions_fn: Callable[..., int] | None = None

    def update_current_user_profile(
        self,
        user_id: str,
        *,
        email: str | None = None,
        password: str | None = None,
        current_password: str | None = None,
        keep_session_token: str | None = None,
    ) -> dict | None:
        with self.session_factory() as session:
            row = session.get(UserAccountRow, user_id)
            if not row:
                return None
            if email is not None:
                email = email.strip()
                if not email:
                    raise ValueError("email is required")
                row.email = email
            if password is not None and password:
                if not current_password or not self.verify_password_fn(
                    current_password, row.password_hash
                ):
                    raise CodedValueError(CURRENT_PASSWORD_INVALID_DETAIL)
                row.password_hash = self.hash_password_fn(password)
                # The device that made the change stays signed in; any other
                # may be the reason for it.
                if self.end_sessions_fn is not None:
                    self.end_sessions_fn(session, row.id, keep_token=keep_session_token)
            session.commit()
            session.refresh(row)
            group_name = session.get(UserGroupRow, row.group_id).name if row.group_id else None
            return self.user_to_dict_fn(row, group_name)


@dataclass(frozen=True)
class UserGenerationCounter:
    session_factory: Callable[[], Any]

    def increment_user_generation_count(self, user_id: str, amount: int = 1, *, session=None) -> int | None:
        if amount <= 0:
            raise ValueError("amount must be positive")
        own_session = session is None
        with (self.session_factory() if own_session else nullcontext(session)) as session:
            result = session.execute(
                text(
                    """
                    UPDATE user_accounts
                    SET image_generation_count = COALESCE(image_generation_count, 0) + :amount
                    WHERE id = :user_id
                    """
                ),
                {"amount": amount, "user_id": user_id},
            )
            if result.rowcount == 0:
                if own_session:
                    session.rollback()
                return None
            if own_session:
                session.commit()
            row = session.get(UserAccountRow, user_id)
            if not row:
                return None
            return row.image_generation_count or 0


@dataclass(frozen=True)
class UserAccountDeleter:
    session_factory: Callable[[], Any]
    has_permission_group_fn: Callable[[dict, str], bool]
    holds_no_elevated_group_fn: Callable[[Any], Any]
    owner_actor_fn: Callable[[str], dict]
    owned_by_fn: Callable[[dict, Any], Any]
    delete_acl_for_histories_fn: Callable[[Any, list[str]], None]
    # Told the ids of the works a cascade removed, after the commit, so the
    # thumbnails -- a separate database -- can drop their copies too.
    after_history_delete_fn: Callable[[list[str]], None] | None = None
    # Asked once the account's memberships are gone, inside the transaction.
    admin_remains_fn: Callable[[Any], bool] | None = None

    def delete_user(
        self,
        user_id: str,
        *,
        cascade: bool = False,
        actor: dict | None = None,
    ) -> bool:
        deleted_history_ids: list[str] = []
        with self.session_factory() as session:
            query = session.query(UserAccountRow).filter(UserAccountRow.id == user_id)
            if actor is not None and not self.has_permission_group_fn(actor, "admins"):
                if not self.has_permission_group_fn(actor, "leaders") or not actor.get("group_id"):
                    return False
                query = query.filter(
                    UserAccountRow.group_id == actor["group_id"],
                    self.holds_no_elevated_group_fn(session),
                )
            row = query.first()
            if not row:
                return False
            # The account being deleted, not the one doing the deleting: the cascade
            # selects by ownership so that widening what an admin may write never
            # widens what one deletion removes.
            target_owner = self.owner_actor_fn(user_id)
            if not cascade:
                if (
                    session.query(HistoryRow)
                    .filter(self.owned_by_fn(target_owner, HistoryRow.user_id))
                    .first()
                ):
                    raise CodedValueError(USER_HAS_HISTORY_DETAIL)
            # The ownership test `owned_by_fn` applies, written out because it
            # has to be an expression a subquery can carry.
            target_nodes = select(LineageNodeRow.id).where(LineageNodeRow.user_id == user_id)
            # Asked before anything is removed. A lineage may cross owners, so
            # another account's derivation can name one of this account's nodes
            # as its parent -- a tombstone included, which is what is left of a
            # work its owner deleted -- and another account's colophon can be
            # about one. Deleting the node would leave those pointing at nothing;
            # the foreign keys refuse that at the commit, and the refusal used to
            # surface as a bare 500. What should become of somebody else's chain
            # when its origin's account goes has not been decided, so the
            # deletion is refused with the reason instead.
            if (
                session.query(LineageEdgeRow.id).filter(
                    LineageEdgeRow.user_id != user_id,
                    or_(
                        LineageEdgeRow.parent_node_id.in_(target_nodes),
                        LineageEdgeRow.child_node_id.in_(target_nodes),
                    ),
                ).first()
                or session.query(OkugakiRow.id).filter(
                    OkugakiRow.user_id != user_id,
                    OkugakiRow.target_node_id.in_(target_nodes),
                ).first()
            ):
                raise CodedValueError(USER_IS_LINEAGE_ORIGIN_DETAIL)
            if cascade:
                deleted_history_ids = [
                    item_id
                    for item_id, in session.query(HistoryRow.id).filter(
                        self.owned_by_fn(target_owner, HistoryRow.user_id)
                    )
                ]
                self.delete_acl_for_histories_fn(session, deleted_history_ids)
                session.query(HistoryRow).filter(
                    self.owned_by_fn(target_owner, HistoryRow.user_id)
                ).delete()
            # Both directions: the works this account owned, above, and the grants
            # that named this account as a guest, here. Only the first is a cascade;
            # the second would otherwise survive on other people's works.
            session.query(HistoryAclRow).filter(
                HistoryAclRow.subject_type == "user", HistoryAclRow.subject_id == user_id
            ).delete(synchronize_session=False)
            session.query(OkugakiRow).filter(
                self.owned_by_fn(target_owner, OkugakiRow.user_id)
            ).delete()
            session.query(UserSessionRow).filter(UserSessionRow.user_id == user_id).delete()
            session.query(ExternalIdentityRow).filter(ExternalIdentityRow.user_id == user_id).delete()
            session.query(UnreadWordRow).filter(UnreadWordRow.user_id == user_id).delete()
            session.query(LineageEdgeRow).filter(
                self.owned_by_fn(target_owner, LineageEdgeRow.user_id)
            ).delete()
            session.query(LineageNodeRow).filter(
                self.owned_by_fn(target_owner, LineageNodeRow.user_id)
            ).delete()
            session.query(UserPermissionGroupRow).filter(
                UserPermissionGroupRow.user_id == user_id
            ).delete()
            if self.admin_remains_fn is not None and not self.admin_remains_fn(session):
                raise LastAdministratorError()
            for table in _OWNER_KEYED_PIPELINE_ROWS:
                session.query(table).filter(table.owner_id == user_id).delete(
                    synchronize_session=False
                )
            from .saved_context_bodies import prune_unreferenced
            prune_unreferenced(session)
            from .batch_runs import batch_prefix, batch_text_prefix
            from .settings import example_descriptions_key
            session.query(AppSettingRow).filter(or_(
                AppSettingRow.key.startswith(batch_prefix(user_id)),
                AppSettingRow.key.startswith(batch_text_prefix(user_id)),
                AppSettingRow.key == example_descriptions_key(user_id),
            )).delete(synchronize_session=False)
            session.delete(row)
            session.commit()
        if deleted_history_ids and self.after_history_delete_fn is not None:
            self.after_history_delete_fn(deleted_history_ids)
        return True
