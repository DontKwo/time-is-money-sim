"""Color and layout tokens for the HTML report."""

REPORT_CSS: str = """
        body {
            font-family: Arial, sans-serif;
            margin: 20px;
            color: #333;
        }
        .summary-cards {
            display: flex;
            flex-wrap: wrap;
            gap: 15px;
            margin-bottom: 30px;
        }
        .card {
            background-color: #f8f9fa;
            border: 1px solid #dee2e6;
            border-radius: 5px;
            padding: 15px;
            flex: 1;
            min-width: 200px;
            box-shadow: 0 2px 4px rgba(0,0,0,0.1);
        }
        .card h3 {
            margin-top: 0;
            font-size: 1.1em;
            color: #495057;
        }
        .card p {
            font-size: 1.4em;
            font-weight: bold;
            margin-bottom: 0;
            color: #007bff;
        }
        .section {
            margin-bottom: 40px;
        }
        h2 {
            border-bottom: 2px solid #e9ecef;
            padding-bottom: 5px;
        }
        .table {
            width: 100%;
            border-collapse: collapse;
            margin-bottom: 20px;
        }
        .table th, .table td {
            padding: 8px 12px;
            border: 1px solid #dee2e6;
            text-align: left;
        }
        .table th {
            background-color: #e9ecef;
        }
        .table-striped tbody tr:nth-of-type(odd) {
            background-color: #f8f9fa;
        }
        .chart-container {
            width: 100%;
            max-width: 1000px;
            margin: 0 auto;
        }
"""
