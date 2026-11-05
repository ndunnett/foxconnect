(() => {
    'use strict';

    const scale = 0.95;
    const px2pt = 3 / 4;
    const initialRequest = new AbortController();

    document.addEventListener("DOMContentLoaded", onLoad, false);
    window.addEventListener("resize", onResize);

    document.addEventListener("htmx:beforeRequest", event => {
        if (event.detail.elt.id === "depth") {
            initialRequest.abort();
        }
    });

    document.addEventListener("htmx:afterRequest", event => {
        if (event.detail.elt.id === "depth" && event.detail.successful) {
            render(event.detail.xhr.responseText);
        }
    });

    document.addEventListener("htmx:historyRestore", () => {
        window.location.reload();
    });

    async function onLoad() {
        const compound = encodeURIComponent(document.getElementById("compound").value);
        const block = encodeURIComponent(document.getElementById("block").value);
        const depth = document.getElementById("depth").value;
        const endpoint = "/blocks/" + compound + "/" + block + "/connection_diagram/dot?depth=" + depth;

        try {
            const response = await fetch(endpoint, {signal: initialRequest.signal});

            if (!response.ok) {
                throw new Error("Unable to load connection diagram: " + response.status);
            }

            render(await response.text());
        } catch (error) {
            if (error.name !== "AbortError") {
                throw error;
            }
        }
    }

    function render(dot) {
        const navbarHeight = document.getElementById("navbar").clientHeight;
        const container = d3.select("#diagram-container");

        container.graphviz()
            .tweenShapes(false)
            .tweenPaths(false)
            .zoomScaleExtent([0.1, 100])
            .attributer(datum => {
                if (datum.tag === "svg") {
                    datum.attributes = {
                        ...datum.attributes,
                        viewBox: calculateViewBox(datum.attributes.viewBox),
                        width: document.body.clientWidth,
                        height: document.body.clientHeight - navbarHeight,
                        id: "diagram-svg",
                    };
                }
            })
            .renderDot(dot);
    }

    function calculateViewBox(viewBox) {
        const [vx, vy, vw, vh] = viewBox.split(' ').map(Number);
        const gw = vw / px2pt;
        const gh = vh / px2pt;
        const w = gw / scale;
        const h = gh / scale;
        const x = -(w - gw) / 2;
        const y = -(h - gh) / 2;
        return [x * px2pt, y * px2pt, w * px2pt, h * px2pt].join(' ');
    }

    function onResize() {
        const navbarHeight = document.getElementById("navbar").clientHeight;

        const svg = document.getElementById("diagram-svg");
        if (svg) {
            svg.setAttribute("width", document.body.clientWidth);
            svg.setAttribute("height", document.body.clientHeight - navbarHeight);
        }
    }
})();
