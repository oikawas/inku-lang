"""Owner and registration admission before a Vision operation creates images."""

import httpx
from fastapi import HTTPException

from ..chatgpt_store import ChatGPTError
from ..model_settings import provider_for_model
from .common import MODEL_NOT_OFFERED_DETAIL, _model_offered_to


def chatgpt_vision_error(error: ChatGPTError) -> HTTPException:
    # A time limit is temporary too, as when it was reported as unavailable (before step 4).
    status = 503 if error.failure in ("transport_unavailable", "transport_timeout") else 403
    return HTTPException(status_code=status, detail={"code": error.code, "action": error.action})


def prepare_vision_settings(actor: dict, model: str, settings: dict) -> dict:
    provider, model_id = provider_for_model(model, stage="vision", settings=settings, operation="okugaki")
    if provider != "chatgpt":
        if not _model_offered_to(actor, model, stage="vision", purpose="vision", settings=settings, operation="okugaki"):
            raise HTTPException(status_code=403, detail=MODEL_NOT_OFFERED_DETAIL)
        return settings
    from ..chatgpt_provider import pin, transport_error
    from ..model_settings import chatgpt_routing_context, chatgpt_routing_error, send_target
    try:
        profile_id, generation = pin(actor["id"])
        context = chatgpt_routing_context(actor["id"], profile_id=profile_id, generation=generation, invalid_response=True)
        target = send_target(f"chatgpt:{model_id}", stage="vision", settings=settings,
                             operation="okugaki", sign_in=context)
        if not target["offered"]:
            raise ChatGPTError(chatgpt_routing_error(target.get("reason")))
        return {**settings, "chatgpt_owner_id": actor["id"], "chatgpt_profile_id": profile_id,
                "chatgpt_generation": generation}
    except ChatGPTError as error:
        raise chatgpt_vision_error(error) from None
    # The shared core names a time limit and a broken connection (step 4, 2026-11-14).
    except (TimeoutError, httpx.TimeoutException):
        raise chatgpt_vision_error(transport_error("timeout")) from None
    except httpx.HTTPError:
        raise chatgpt_vision_error(transport_error("unavailable")) from None
    except (ValueError, KeyError, TypeError):
        raise chatgpt_vision_error(ChatGPTError("chatgpt_response_invalid")) from None
