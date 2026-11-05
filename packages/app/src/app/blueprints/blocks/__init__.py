from foxdata.models import Block
from foxemu.blocks.calc.block import Calc
from quart import Blueprint, Quart, Request, render_template, url_for
from werkzeug.exceptions import NotFound
from werkzeug.exceptions import NotImplemented as ActionNotImplemented

from app.extensions.foxdata import get_block_from_name
from app.extensions.htmx import BadHtmxRequest, Response, make_response, request

from .connection_graphing import create_dot

bp = Blueprint("blocks", __name__, template_folder="templates", static_folder="static", url_prefix="/blocks")


def init_app(app: Quart) -> None:
    app.register_blueprint(bp)


def get_obj(compound: str, block: str) -> Block:
    """Retrieve block object from application state."""
    if obj := get_block_from_name(compound, block):
        return obj
    else:
        description = f'Block "{compound}:{block}" not found.'
        raise NotFound(description)


async def serve_plain_text(content: str) -> Response:
    """Serve content as plain text."""
    response = await make_response(content, 200)
    response.mimetype = "text/plain"
    return response  # type: ignore[return-value]


def get_depth(request: Request) -> int:
    """Retrieve and validate depth parameter from request args."""
    return max(1, min(5, request.args.get("depth", default=1, type=int)))


@bp.route("/<compound>/<block>/detail")
async def view_detail(compound: str, block: str) -> str:
    """View block detail."""
    return await render_template("view_detail.html.j2", obj=get_obj(compound, block))


@bp.route("/<compound>/<block>/connection_diagram")
async def view_connection_diagram(compound: str, block: str) -> str:
    """View connection diagram using d3-graphviz to render .svg in WebAssembly."""
    return await render_template(
        "view_connection_diagram.html.j2",
        obj=get_obj(compound, block),
        depth=get_depth(request),
    )


@bp.route("/<compound>/<block>/connection_diagram/dot")
async def connection_diagram_dot(compound: str, block: str) -> Response:
    """Construct connection diagram in DOT format and serve as plain text."""
    return await serve_plain_text(await create_dot(get_obj(compound, block), get_depth(request)))


@bp.route("/<compound>/<block>/connection_diagram/update")
async def connection_diagram_update(compound: str, block: str) -> Response:
    """Render the selected depth and update the diagram's browser URL."""
    if request.htmx.request:
        depth = get_depth(request)
        response = await serve_plain_text(await create_dot(get_obj(compound, block), depth))
        response.htmx.push_url(
            url_for("blocks.view_connection_diagram", compound=compound, block=block, depth=depth),
        )
        return response

    raise BadHtmxRequest


@bp.route("/<compound>/<block>/logic_diagram")
async def view_logic_diagram(compound: str, block: str) -> str:
    """View CALC logic diagram using d3-graphviz to render .svg in WebAssembly."""
    obj = get_obj(compound, block)

    if obj["TYPE"] != "CALC":
        description = f'Logic diagram cannot be generated, "{compound}:{block}" is not a CALC block.'
        raise ActionNotImplemented(description)

    return await render_template("view_logic_flow.html.j2", obj=obj)


@bp.route("/<compound>/<block>/logic_diagram/dot")
async def logic_diagram_dot(compound: str, block: str) -> Response:
    """Construct CALC logic diagram in DOT format and serve as plain text."""
    return await serve_plain_text(Calc.from_block(get_obj(compound, block)).generate_dot())
