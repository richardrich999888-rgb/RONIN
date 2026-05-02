/**
 * KAIRON Core - GraphExporter
 * Export the intelligence graph in various formats
 * 
 * Supports JSON, GraphML, DOT (Graphviz), and Cytoscape formats
 * Copyright © 2026 SYNTRIASS LABS PRIVATE LIMITED.
 */

import { IntelligenceGraph } from './IntelligenceGraph';
import { ExportFormat } from './types';

/**
 * GraphExporter - Exports the SIG in multiple formats
 */
export class GraphExporter {
    private graph: IntelligenceGraph;

    constructor(graph: IntelligenceGraph) {
        this.graph = graph;
    }

    /**
     * Export graph to specified format
     */
    export(format: ExportFormat): string {
        switch (format) {
            case ExportFormat.JSON:
                return this.toJSON();
            case ExportFormat.GRAPHML:
                return this.toGraphML();
            case ExportFormat.DOT:
                return this.toDOT();
            case ExportFormat.CYTOSCAPE:
                return this.toCytoscape();
            default:
                return this.toJSON();
        }
    }

    /**
     * Export to JSON format
     */
    toJSON(): string {
        const nodes = this.graph.getAllNodes().map(n => n.toJSON());
        const edges = this.graph.getAllEdges().map(e => e.toJSON());
        const stats = this.graph.getStats();

        return JSON.stringify({
            version: '1.0',
            exportedAt: new Date().toISOString(),
            stats: {
                nodeCount: stats.nodeCount,
                edgeCount: stats.edgeCount,
                averageThreatScore: stats.averageThreatScore,
                highRiskNodeCount: stats.highRiskNodeCount
            },
            nodes,
            edges
        }, null, 2);
    }

    /**
     * Export to GraphML format (for Gephi, yEd, etc.)
     */
    toGraphML(): string {
        const nodes = this.graph.getAllNodes();
        const edges = this.graph.getAllEdges();

        let xml = '<?xml version="1.0" encoding="UTF-8"?>\n';
        xml += '<graphml xmlns="http://graphml.graphdrawing.org/xmlns">\n';

        // Define node attributes
        xml += '  <key id="type" for="node" attr.name="type" attr.type="string"/>\n';
        xml += '  <key id="threatScore" for="node" attr.name="threatScore" attr.type="double"/>\n';
        xml += '  <key id="classification" for="node" attr.name="classification" attr.type="string"/>\n';

        // Define edge attributes
        xml += '  <key id="edgeType" for="edge" attr.name="edgeType" attr.type="string"/>\n';
        xml += '  <key id="weight" for="edge" attr.name="weight" attr.type="double"/>\n';

        xml += '  <graph id="SIG" edgedefault="directed">\n';

        // Add nodes
        for (const node of nodes) {
            xml += `    <node id="${this.escapeXml(node.id)}">\n`;
            xml += `      <data key="type">${node.type}</data>\n`;
            xml += `      <data key="threatScore">${node.threatScore}</data>\n`;
            xml += `      <data key="classification">${node.classification}</data>\n`;
            xml += '    </node>\n';
        }

        // Add edges
        for (const edge of edges) {
            xml += `    <edge source="${this.escapeXml(edge.sourceId)}" target="${this.escapeXml(edge.targetId)}">\n`;
            xml += `      <data key="edgeType">${edge.type}</data>\n`;
            xml += `      <data key="weight">${edge.weight}</data>\n`;
            xml += '    </edge>\n';
        }

        xml += '  </graph>\n';
        xml += '</graphml>';

        return xml;
    }

    /**
     * Export to DOT format (for Graphviz)
     */
    toDOT(): string {
        const nodes = this.graph.getAllNodes();
        const edges = this.graph.getAllEdges();

        let dot = 'digraph SyntriassGraph {\n';
        dot += '  rankdir=LR;\n';
        dot += '  node [shape=box];\n\n';

        // Add nodes with styling based on threat level
        for (const node of nodes) {
            const color = this.getThreatColor(node.threatScore);
            const label = `${node.id}\\n${(node.threatScore * 100).toFixed(0)}%`;
            dot += `  "${this.escapeDot(node.id)}" [label="${label}" fillcolor="${color}" style=filled];\n`;
        }

        dot += '\n';

        // Add edges
        for (const edge of edges) {
            const style = edge.suspicious ? 'dashed' : 'solid';
            const penwidth = Math.max(1, edge.weight * 3);
            dot += `  "${this.escapeDot(edge.sourceId)}" -> "${this.escapeDot(edge.targetId)}" `;
            dot += `[label="${edge.type}" style=${style} penwidth=${penwidth}];\n`;
        }

        dot += '}\n';

        return dot;
    }

    /**
     * Export to Cytoscape format (for web visualization)
     */
    toCytoscape(): string {
        const nodes = this.graph.getAllNodes();
        const edges = this.graph.getAllEdges();

        const elements = {
            nodes: nodes.map(n => ({
                data: {
                    id: n.id,
                    type: n.type,
                    threatScore: n.threatScore,
                    classification: n.classification,
                    confidence: n.confidence,
                    label: n.id.substring(0, 10) + '...'
                },
                classes: n.isHighRisk() ? 'high-risk' : 'normal'
            })),
            edges: edges.map(e => ({
                data: {
                    id: e.id,
                    source: e.sourceId,
                    target: e.targetId,
                    type: e.type,
                    weight: e.weight,
                    suspicious: e.suspicious
                },
                classes: e.suspicious ? 'suspicious' : 'normal'
            }))
        };

        // Include recommended styles
        const style = [
            { selector: 'node', style: { 'background-color': '#666', 'label': 'data(label)' } },
            { selector: 'node.high-risk', style: { 'background-color': '#f44336' } },
            { selector: 'edge', style: { 'width': 'mapData(weight, 0, 1, 1, 5)', 'line-color': '#999', 'target-arrow-color': '#999', 'target-arrow-shape': 'triangle' } },
            { selector: 'edge.suspicious', style: { 'line-color': '#ff9800', 'line-style': 'dashed' } }
        ];

        return JSON.stringify({ elements, style }, null, 2);
    }

    /**
     * Export high-risk nodes only
     */
    exportHighRiskSubgraph(format: ExportFormat = ExportFormat.JSON): string {
        const highRiskNodes = this.graph.getHighRiskNodes();
        const highRiskIds = new Set(highRiskNodes.map(n => n.id));

        // Include edges between high-risk nodes
        const relevantEdges = this.graph.getAllEdges().filter(e =>
            highRiskIds.has(e.sourceId) || highRiskIds.has(e.targetId)
        );

        // Create a temporary export object
        const subgraph = {
            version: '1.0',
            type: 'high_risk_subgraph',
            exportedAt: new Date().toISOString(),
            nodes: highRiskNodes.map(n => n.toJSON()),
            edges: relevantEdges.map(e => e.toJSON())
        };

        return JSON.stringify(subgraph, null, 2);
    }

    // --- Private Helpers ---

    private escapeXml(str: string): string {
        return str
            .replace(/&/g, '&amp;')
            .replace(/</g, '&lt;')
            .replace(/>/g, '&gt;')
            .replace(/"/g, '&quot;')
            .replace(/'/g, '&apos;');
    }

    private escapeDot(str: string): string {
        return str.replace(/"/g, '\\"');
    }

    private getThreatColor(score: number): string {
        if (score >= 0.8) return '#f44336'; // Red
        if (score >= 0.6) return '#ff9800'; // Orange
        if (score >= 0.4) return '#ffeb3b'; // Yellow
        if (score >= 0.2) return '#8bc34a'; // Light green
        return '#4caf50'; // Green
    }
}
